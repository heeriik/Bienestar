<#
    Trae de nuget.org lo que empaquetar.ps1 necesita de Microsoft (25 MB). No está en el
    repositorio porque tiene sus propias condiciones. Hace falta una sola vez:

        powershell -ExecutionPolicy Bypass -File paquete\traer-herramientas.ps1
#>
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue' # con la barra de progreso, tarda muchísimo más
[Net.ServicePointManager]::SecurityProtocol = 'Tls12'
Add-Type -AssemblyName System.IO.Compression.FileSystem

$piezas = @(
    @{
        Nombre = 'microsoft.windows.sdk.buildtools'; Version = '10.0.28000.3231'
        Huella = '8A4264AE5B6294FBE74718F954FE276A5EE88C0DF2B2483A6E5F53CE2BE963D0'
        De = 'bin/10.0.28000.0/x64'; A = "$PSScriptRoot\herramientas"
        Archivos = 'appxpackaging.dll', 'appxsip.dll', 'makeappx.exe', 'makepri.exe', 'mrmsupport.dll', 'msisip.dll', 'mssign32.dll',
            'opcservices.dll', 'signtool.exe', 'signtool.exe.manifest', 'wintrust.dll', 'wintrust.dll.ini',
            'Microsoft.Windows.Build.Appx.AppxPackaging.dll.manifest', 'Microsoft.Windows.Build.Appx.AppxSip.dll.manifest',
            'Microsoft.Windows.Build.Appx.OpcServices.dll.manifest', 'Microsoft.Windows.Build.Signing.mssign32.dll.manifest',
            'Microsoft.Windows.Build.Signing.wintrust.dll.manifest'
    }
    @{
        Nombre = 'microsoft.windowsappsdk.widgets'; Version = '2.7.2'
        Huella = 'DDFFB412C45F0B42005CA181167B12EC9A60E02F9FE6CBBED36A93E08ABD9B0F'
        De = 'metadata'; A = $PSScriptRoot
        Archivos = @('Microsoft.Windows.Widgets.winmd')
    }
)
foreach ($p in $piezas) {
    $bajado = Join-Path ([IO.Path]::GetTempPath()) "$($p.Nombre).$PID.nupkg"
    try {
        "Bajando $($p.Nombre) $($p.Version)..."
        Invoke-WebRequest "https://api.nuget.org/v3-flatcontainer/$($p.Nombre)/$($p.Version)/$($p.Nombre).$($p.Version).nupkg" -OutFile $bajado -UseBasicParsing
        if ((Get-FileHash $bajado).Hash -ne $p.Huella) { throw "Lo que ha llegado no es $($p.Nombre) $($p.Version)." }
        New-Item -ItemType Directory -Force $p.A | Out-Null
        $zip = [IO.Compression.ZipFile]::OpenRead($bajado)
        try {
            foreach ($a in $p.Archivos) { [IO.Compression.ZipFileExtensions]::ExtractToFile($zip.GetEntry("$($p.De)/$a"), "$($p.A)\$a", $true) }
        } finally { $zip.Dispose() }
    } finally { Remove-Item $bajado -ErrorAction SilentlyContinue }
}
'Hecho: ya puedes ejecutar paquete\empaquetar.ps1'
