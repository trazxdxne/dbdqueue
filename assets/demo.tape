# VHS Tape: Dead By Queue (dbdq) Demo
# Documentation: https://github.com/charmbracelet/vhs

# Output declaration
Output assets/demo.gif

# Terminal Settings
Set Shell "powershell"
Set FontSize 15
Set FontFamily "Consolas"
Set Theme "Catppuccin Mocha"
Set Width 1100
Set Height 640
Set WindowBar "Colorful"
Set Framerate 30
Set LoopOffset 50%
Set PlaybackSpeed 1.0
Set TypingSpeed 60ms
Set Padding 20

# Setup: wire dbdq function to local release binary and clear prompt
Hide
Type "$binary = (Resolve-Path './target/release/dbdq.exe').Path; function dbdq { & $binary @args }; Clear-Host"
Enter
Sleep 600ms
Show

# 1. Natural CLI invocation
Type "dbdq"
Sleep 500ms
Enter

# 2. Wait for Best Pick hero card, live queues, and AWS pings
Sleep 3s

# 3. Navigate table rows
Down@300ms 3
Sleep 1s
Up@300ms 2
Sleep 1s

# 4. Cycle sort order (Killer -> Survivor -> Ping -> Killer)
Type "s"
Sleep 1s
Type "s"
Sleep 1s
Type "s"
Sleep 1s

# 5. Toggle time format (Exact -> ~Rounded -> Exact)
Type "t"
Sleep 1100ms
Type "t"
Sleep 1s

# 6. Toggle matchmaking mode (Standard -> Event -> Standard)
Type "m"
Sleep 1500ms
Type "m"
Sleep 1s

# 7. Trigger manual refresh (braille spinner & confirmation notice)
Type "r"
Sleep 3s

# 8. Preview Region Locker modal (move, toggle, invert, cancel safely)
Type "l"
Sleep 900ms
Down@300ms 2
Sleep 600ms
Space
Sleep 800ms
Type "i"
Sleep 1s

# Close modal safely without modifying hosts or requiring UAC
Escape
Sleep 1s

# 9. Exit cleanly
Escape
Sleep 1200ms
