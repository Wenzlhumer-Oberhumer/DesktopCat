# Installs the latest Desktop Cat release: irm <raw url of this file> | iex
# A function keeps preferences and variables out of the caller's session.
function Install-DesktopCat {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue' # the progress bar makes 5.1 downloads very slow

    if ($env:OS -ne 'Windows_NT') { throw 'Dieses Skript braucht Windows.' }
    foreach ($mutexName in 'MochiDesktopPetMutex', 'MochiSeasonsOnlyMutex') {
        $mutex = $null
        if ([Threading.Mutex]::TryOpenExisting($mutexName, [ref]$mutex)) {
            $mutex.Dispose()
            throw 'Bitte beende Desktop Cat und die Saison-Welt und starte den Befehl erneut.'
        }
    }

    try { $release = Invoke-RestMethod 'https://api.github.com/repos/Wenzlhumer-Oberhumer/DesktopCat/releases/latest' }
    catch { throw "GitHub ist nicht erreichbar: $_" }
    if ($release.tag_name -cnotmatch '^v\d+\.\d+\.\d+$') { throw 'Das Release hat keine passende Versionsnummer.' }
    $version = $release.tag_name.Substring(1)
    $exeName = "DesktopCat-Setup-$version.exe"
    $exeAsset = $release.assets | Where-Object { $_.name -ceq $exeName }
    if (!$exeAsset) { throw 'Im Release fehlt das Setup.' }
    $sumAsset = $release.assets | Where-Object { $_.name -ceq "$exeName.sha256" }
    if (!$sumAsset) { throw 'Im Release fehlt die SHA-256-Datei.' }

    $folder = Join-Path ([IO.Path]::GetTempPath()) "desktopcat-$([guid]::NewGuid())"
    $null = New-Item -ItemType Directory -Path $folder
    try {
        $exe = Join-Path $folder $exeName
        Invoke-WebRequest -UseBasicParsing -Uri $exeAsset.browser_download_url -OutFile $exe
        Invoke-WebRequest -UseBasicParsing -Uri $sumAsset.browser_download_url -OutFile "$exe.sha256"
        $hash = (Get-FileHash -Algorithm SHA256 -LiteralPath $exe).Hash.ToLowerInvariant()
        if ((Get-Content -Raw -LiteralPath "$exe.sha256").TrimEnd("`r", "`n") -cne "$hash  $exeName") {
            throw 'Die SHA-256-Summe stimmt nicht. Es wurde nichts installiert.'
        }

        # The installer would tick autostart again on its own, so say what the player has now.
        $run = Get-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name 'Desktop Cat', 'Mochi' -ErrorAction SilentlyContinue
        $tasks = if ($run) { 'autostart' } else { '!autostart' }
        $p = Start-Process -FilePath $exe -PassThru -ArgumentList '/SILENT', '/SUPPRESSMSGBOXES', '/NORESTART',
            '/NOCLOSEAPPLICATIONS', '/NORESTARTAPPLICATIONS', "/MERGETASKS=$tasks"
        $null = $p.Handle # without it 5.1 loses the exit code
        $p.WaitForExit() # not -Wait: that would also wait for the app the installer launches
        if ($p.ExitCode -ne 0) { throw "Das Setup ist fehlgeschlagen (Code $($p.ExitCode))." }
    }
    finally { Remove-Item -LiteralPath $folder -Recurse -Force -ErrorAction SilentlyContinue }

    Write-Host "Desktop Cat $version ist installiert."
}
Install-DesktopCat
