Napoleon Fixes 0.3.0  -  for Napoleon: Total War (Steam)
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

Multiplayer connection settings ([network] in the ini) - EXPERIMENTAL, UNTESTED
-------------------------------------------------------------------------------
These are for finding out why joining a friend's game sometimes fails with "No response from
host". They are not known to fix anything yet. The defaults are the game's own behaviour, except
that the log is on.

  net_log = true          Writes what a join is doing into napoleon-fixes.log: the game's
                          connection state, each connection attempt and how it ended (for
                          example "timeout during connect"), whether Steam connected directly or
                          through its relay, and Steam's own peer-to-peer error. Steam IDs show
                          only their last 4 digits and IP addresses only their first two parts
                          (a.b.x.x), so the log can be posted in a bug report. Needs log = true.
  net_poll_ms = 50        How often (milliseconds) net_log asks Steam about a join that is still
                          connecting (10 to 1000). Settled connections: at most every 250 ms.
  relay_join = false      true: when you join, Steam may route the connection through its own
                          servers if the two PCs cannot connect directly (the game turns this
                          off). Only the route changes, not the game data. A relayed game may
                          have a little more lag. It also turns relay on for the host's own
                          connection to itself when you host (the game uses the same code).
                          UNTESTED: whether a host without this accepts a relayed join, and
                          whether the host also needs relay_host.
  relay_host = false      true: the same for games you host (the connection other players
                          join). UNTESTED, like relay_join.
  join_window_seconds = 15     How long a join may take before "No response from host"
                               (5 to 300; the game's own value is 15).
  socket_timeout_seconds = 10  How long each connection attempt may take inside that time
                               (1 to 120; the game's own value is 10).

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
