Napoleon Fixes 0.2.1  -  for Napoleon: Total War (Steam)
=========================================================

What it does
------------
- Fullscreen becomes borderless fullscreen. Alt-tab works instantly and the game no longer
  minimises itself, so a multiplayer battle no longer stops for everyone while you are tabbed out.
- Windowed at your monitor's resolution also becomes borderless (same result, either way works).
- The game keeps running even if you minimise it. Without this a minimised game stops completely,
  in Windowed mode too. In a single-player battle that means the battle carries on while you are
  away: use the game's pause. (Turn it off with keep_running_minimised = false.)
- The mouse stays inside the game while it is in front (edge scrolling works with two monitors).
  It is let go as soon as you alt-tab.

Measured on the main menu, 2026-12-13 (frames the game ran per 2 seconds):
                        in front   minimised   behind other windows
  game's own Fullscreen   ~3000        0            0
  game's own Windowed     ~2200        0          ~2200
  with Napoleon Fixes     ~2100     ~2000         ~2000

It only changes how the game's window behaves. It does not touch any game data, so you can still
play multiplayer with friends who do not have it.

One thing it cannot fix: if a friend WITHOUT it alt-tabs out of the game's own Fullscreen, the
game still pauses for everyone. Give them this, or have them play in Windowed mode and not
minimise.

Install
-------
1. Close the game.
2. In Steam: right-click Napoleon: Total War > Manage > Browse local files.
3. Copy dinput8.dll and napoleon-fixes.ini into that folder (next to Napoleon.exe).
4. Start the game as usual. In Options > Graphics, use Fullscreen (or Windowed at your
   monitor's resolution). Nothing else to set up.

Settings
--------
Open napoleon-fixes.ini in Notepad. Every fix can be turned off (true / false). Changes apply the
next time the game starts.

If something goes wrong, napoleon-fixes.log (next to Napoleon.exe) says what was fixed and what
failed. Send that file along with your report.

Uninstall
---------
Delete dinput8.dll (and napoleon-fixes.ini / napoleon-fixes.log) from the game folder.

Notes
-----
- Made for the current Steam version of the game. After a game update that changes the parts
  it relies on, it switches those fixes off by itself (the log says which) instead of breaking.
- Other mods that also use a dinput8.dll cannot be installed at the same time.
- If you used the older version (a Steam launch option), it is not needed any more. The
  Napoleon-Borderless.bat installer removes it for you; by hand: Steam > right-click Napoleon >
  Properties > General > Launch Options, and delete the conhost/powershell text.
- Needs Windows 10 or 11.
