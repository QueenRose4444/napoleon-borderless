# Napoleon: Total War - Borderless Fullscreen

Makes the Steam version of Napoleon: Total War (Definitive Edition) run as a borderless window
that fills your main monitor, so alt-tab is instant and a second screen works normally.

## Install

1. Download `Napoleon-Borderless.bat` from the [latest release](../../releases/latest) and close the game.
2. Double-click `Napoleon-Borderless.bat` and choose **1**. (Windows may warn about a downloaded
   script: it is plain text, so you can open it in Notepad and read it first.)
3. If Steam is open it asks to close it (Steam only saves launch options while closed), then offers to start it again.
4. Start Napoleon from Steam as usual.

Run it again and choose **2** to uninstall.

## What it does

- Copies `napoleon-borderless.ps1` into the game folder.
- Sets the game's Steam launch option to
  `"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe" -WindowStyle Hidden -ExecutionPolicy Bypass -File "<game folder>\napoleon-borderless.ps1" %command%`
  (Steam needs the full path: a bare `powershell.exe` gives "Missing game executable")
  (any launch options you already had are kept after it).
- Each launch, that script sets the game to windowed at your main monitor's resolution, starts it,
  removes the window frame and fits it to the main monitor, and keeps it that way until the game quits.
- Backups: `localconfig.vdf.borderless-backup` (Steam) and `preferences.script.txt.borderless-backup` (game settings).
- Uninstall removes the launch option and the script and puts the fullscreen setting back.

No game files are changed. Nothing runs except when you start the game.

## Building

`powershell -ExecutionPolicy Bypass -File build.ps1` builds `dist/` from `src/`.
Tests: `tests/test-modules.ps1` (VDF, prefs and launch option logic, on copies) and `tests/test-bat.ps1` (the built .bat).
