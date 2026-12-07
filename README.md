# Napoleon: Total War - Borderless Fullscreen

Makes the Steam version of Napoleon: Total War (Definitive Edition) run as a borderless window
that fills your main monitor, so alt-tab is instant and a second screen works normally.

## Install

1. Download `Napoleon-Borderless.bat` from the [latest release](../../releases/latest) and close the game.
2. Double-click `Napoleon-Borderless.bat` and choose **1**. (Windows may warn about a downloaded
   script: it is plain text, so you can open it in Notepad and read it first.)
3. If Steam is open it asks to restart it (Steam only saves launch options while closed).
   If you say no, the launch option is put on your clipboard to paste yourself.
4. Start Napoleon from Steam as usual.

Run it again and choose **2** to uninstall. Updating from an older version: run the new one and choose **1**.

## What it does

- Copies `napoleon-borderless.ps1` into the game folder.
- Sets the game's Steam launch option to
  `"C:\Windows\System32\conhost.exe" --headless "C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe" -nop -ep bypass -f "<game folder>\napoleon-borderless.ps1" %command%`
  (full paths because Steam needs them; `conhost --headless` so no PowerShell window shows, even with Windows Terminal as the default terminal)
  (any launch options you already had are kept after it).
- Each launch, that script sets the game to windowed at your main monitor's resolution, starts it,
  removes the window frame and fits it to the main monitor, and keeps it that way until the game quits.
- Backups: `localconfig.vdf.borderless-backup` (Steam) and `preferences.script.txt.borderless-backup` (game settings).
- Uninstall removes the launch option and the script and puts the fullscreen setting back.

No game files are changed. Nothing runs except when you start the game.

## Building

`powershell -ExecutionPolicy Bypass -File build.ps1` builds `dist/` from `src/`.
Tests: `tests/test-modules.ps1` (VDF, prefs and launch option logic, on copies), `tests/test-launch.ps1`
(the launch option run the way Steam runs it, with a stand-in script) and `tests/test-bat.ps1` (the built .bat).
