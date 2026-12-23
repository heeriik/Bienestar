<#
    Hace el paquete de Bienestar con Bienestar.exe y lo que hay en esta carpeta. Se ejecuta en
    Windows, después de compilar y de dejar el .exe en su sitio.

    Para la Microsoft Store, con los nombres que hay en tienda.json. Sale «Bienestar-1.2.3.msix»
    sin firmar, porque la firma la pone la Tienda al publicarlo:

        powershell -ExecutionPolicy Bypass -File paquete\empaquetar.ps1 -Tienda

    Para probarlo en este PC, «Instalar Bienestar.msix», firmado:

        powershell -ExecutionPolicy Bypass -File paquete\empaquetar.ps1

    La primera vez crea el certificado «Bienestar» en el almacén personal de este usuario, con
    una clave que no se puede copiar a otro sitio. Windows solo instala el paquete si el PC se
    fía de ese certificado; cómo se hace está en README.md.
#>
param(
    [string]$Exe = "$PSScriptRoot\..\Bienestar.exe",
    [string]$Salida = "$PSScriptRoot\..\..",
    [switch]$Tienda
)
$ErrorActionPreference = 'Stop'
if (-not (Test-Path "$PSScriptRoot\herramientas\makeappx.exe")) { throw 'Faltan las herramientas de Microsoft: ejecuta antes paquete\traer-herramientas.ps1' }

function Usar($programa) {
    $dice = & "$PSScriptRoot\herramientas\$programa" @args
    if ($LASTEXITCODE) { throw "$programa ha fallado ($LASTEXITCODE):`n$($dice -join "`n")" }
}

$Exe = (Resolve-Path $Exe).Path
if ((Get-Content "$PSScriptRoot\..\Cargo.toml" -Raw) -notmatch '(?m)^version = "(\d+\.\d+\.\d+)"') { throw 'Cargo.toml no dice la versión.' }
$version = $Matches[1]
$suya = (Get-Item $Exe).VersionInfo.FileVersion
if ($suya -notmatch "^$([regex]::Escape($version))(\.0)?$") { throw "El código es la $version, pero $Exe es la ${suya}: hay que compilar antes." }

[xml]$ficha = Get-Content "$PSScriptRoot\AppxManifest.xml" -Raw -Encoding UTF8
$paso = 0 # la Tienda se queda con el último número de la versión: tiene que ser 0
if ($Tienda) {
    $datos = Get-Content "$PSScriptRoot\tienda.json" -Raw -Encoding UTF8 | ConvertFrom-Json
    foreach ($d in 'Name', 'Publisher', 'PublisherDisplayName', 'DisplayName') {
        if (-not $datos.$d) { throw "Falta «$d» en paquete\tienda.json. Está en Partner Center, en «Product identity»." }
    }
    $ficha.Package.Identity.Name = $datos.Name
    $ficha.Package.Identity.Publisher = $datos.Publisher
    $ficha.Package.Properties.PublisherDisplayName = $datos.PublisherDisplayName
    $ficha.Package.Properties.DisplayName = $datos.DisplayName
    $archivo = "Bienestar-$version.msix"
} else {
    # Windows no cambia un paquete por otro distinto con el mismo número. Si la instalada ya
    # es esta versión, se sube el último.
    if ("$((Get-AppxPackage Bienestar).Version)" -match "^$([regex]::Escape($version))\.(\d+)$") { $paso = [int]$Matches[1] + 1 }
    $archivo = 'Instalar Bienestar.msix'

    $certificado = Get-ChildItem Cert:\CurrentUser\My |
        Where-Object { $_.Subject -eq 'CN=Bienestar' -and $_.HasPrivateKey -and $_.NotAfter -gt (Get-Date).AddMonths(1) } |
        Sort-Object NotAfter | Select-Object -Last 1
    if (-not $certificado) {
        # Solo sirve para firmar programas, y no puede avalar otros certificados.
        $certificado = New-SelfSignedCertificate -Type Custom -Subject 'CN=Bienestar' -FriendlyName 'Bienestar (firma de la app)' `
            -KeyUsage DigitalSignature -KeyExportPolicy NonExportable -NotAfter (Get-Date).AddYears(5) -CertStoreLocation Cert:\CurrentUser\My `
            -TextExtension '2.5.29.37={text}1.3.6.1.5.5.7.3.3', '2.5.29.19={text}'
        "Certificado nuevo: $($certificado.Thumbprint)"
    }
    Export-Certificate -Cert $certificado -FilePath "$PSScriptRoot\Bienestar.cer" | Out-Null
}
$ficha.Package.Identity.Version = "$version.$paso"

New-Item -ItemType Directory -Force $Salida | Out-Null
$paquete = Join-Path (Resolve-Path $Salida).Path $archivo
$taller = Join-Path ([IO.Path]::GetTempPath()) "bienestar-paquete-$PID"
New-Item -ItemType Directory "$taller\indice" | Out-Null
try {
    $ficha.Save("$taller\AppxManifest.xml")
    # El índice guarda cada imagen con su carpeta, que es como la pide la ficha: Assets\...
    Copy-Item "$PSScriptRoot\Assets" "$taller\indice\Assets" -Recurse
    Usar makepri.exe new /pr "$taller\indice" /cf "$PSScriptRoot\priconfig.xml" /mn "$taller\AppxManifest.xml" /of "$taller\resources.pri" /o

    $dentro = [ordered]@{
        "$taller\AppxManifest.xml" = 'AppxManifest.xml'
        "$taller\resources.pri" = 'resources.pri'
        $Exe = 'Bienestar.exe'
        "$PSScriptRoot\Microsoft.Windows.Widgets.winmd" = 'Microsoft.Windows.Widgets.winmd'
    }
    Get-ChildItem "$PSScriptRoot\Assets" -Filter *.png | ForEach-Object { $dentro[$_.FullName] = "Assets\$($_.Name)" }
    @('[Files]') + $dentro.GetEnumerator().ForEach({ "`"$($_.Key)`" `"$($_.Value)`"" }) | Set-Content "$taller\lista.txt" -Encoding UTF8
    Usar makeappx.exe pack /f "$taller\lista.txt" /p "$taller\Bienestar.msix" /o
    if (-not $Tienda) { Usar signtool.exe sign /fd SHA256 /s My /sha1 $certificado.Thumbprint "$taller\Bienestar.msix" }
    Move-Item "$taller\Bienestar.msix" $paquete -Force
} finally {
    Remove-Item $taller -Recurse -Force
}

"Hecho: $paquete ($version.$paso, $([Math]::Round((Get-Item $paquete).Length / 1KB)) KB)"
if (-not $Tienda -and -not (Test-Path "Cert:\LocalMachine\TrustedPeople\$($certificado.Thumbprint)")) {
    'Este PC todavía no se fía del certificado, y Windows no dejará instalarla. En una consola de administrador:'
    "    certutil -addstore TrustedPeople `"$PSScriptRoot\Bienestar.cer`""
}
