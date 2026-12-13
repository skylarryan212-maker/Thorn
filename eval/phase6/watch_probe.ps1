# Ends a shell command that hangs inside a trial session: a `python -` that has waited on stdin for
# 3 minutes, or any shell a trial session started more than 8 minutes ago.
# On this machine `python` is the Microsoft Store alias, and `python - <<'EOF'` with an empty
# heredoc never returns; some commands also read a stdin that never closes (`cat >> /dev/null`).
# Claude Code moves such a command to the background and waits for it before ending the milestone.
# Builds and tests here take well under a minute. Every stop is logged to runs/watch.log.
param([int]$Minutes = 120)
$log = Join-Path $PSScriptRoot 'runs\watch.log'
$end = (Get-Date).AddMinutes($Minutes)
while ((Get-Date) -lt $end) {
    $all = Get-CimInstance Win32_Process
    $byId = @{}
    foreach ($p in $all) { $byId[[int]$p.ProcessId] = $p }
    foreach ($p in $all) {
        $age = ((Get-Date) - $p.CreationDate).TotalSeconds
        $probe = $p.Name -like 'python*.exe' -and $p.CommandLine -match 'python\.exe"?\s+-\s*$' -and $age -ge 180
        $parent = $byId[[int]$p.ParentProcessId]
        $shell = $p.Name -eq 'bash.exe' -and $parent -and $parent.Name -eq 'claude.exe' -and $age -ge 480
        if (-not ($probe -or $shell)) { continue }
        $cur = $p; $claude = $null; $run = ''
        for ($i = 0; $i -lt 10 -and $cur; $i++) {
            $cur = $byId[[int]$cur.ParentProcessId]
            if (-not $cur) { break }
            if (-not $run -and $cur.CommandLine -match 'p6[\\/](r\d+)') { $run = $Matches[1] }
            if ($cur.Name -eq 'claude.exe') { $claude = $cur; break }
        }
        if (-not $claude -or $claude.CommandLine -notmatch '--disable-slash-commands') { continue }
        if ($shell -and -not $run -and $p.CommandLine -match 'p6[\\/](r\d+)') { $run = $Matches[1] }
        # A shell is stopped with everything it started, innermost first.
        $tree = @($p)
        for ($i = 0; $i -lt $tree.Count; $i++) {
            $tree += @($all | Where-Object { $_.ParentProcessId -eq $tree[$i].ProcessId })
        }
        [array]::Reverse($tree)
        foreach ($q in $tree) { Stop-Process -Id $q.ProcessId -Force -Confirm:$false -ErrorAction SilentlyContinue }
        $what = if ($probe) { 'python' } else { 'shell' }
        Add-Content -Path $log -Value ('{0} stopped {1} {2} of {3}, started {4}' -f (Get-Date -Format 'HH:mm:ss'), $what, $p.ProcessId, $run, $p.CreationDate.ToString('HH:mm:ss'))
    }
    Start-Sleep -Seconds 30
}
