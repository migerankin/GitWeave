# 生成 14 个测试场景仓库（需求"十一、测试要求"），用于人工验证图形与操作。
# 用法：powershell -ExecutionPolicy Bypass -File scripts\make-fixtures.ps1
# 输出目录：<项目根>/test-repos/<场景名>

$ErrorActionPreference = 'Continue'
$root = Join-Path $PSScriptRoot '..\test-repos'
$root = [System.IO.Path]::GetFullPath($root)

if (Test-Path $root) {
    Remove-Item -Recurse -Force $root
}
New-Item -ItemType Directory -Force -Path $root | Out-Null

function Invoke-Git([string]$dir, [string[]]$gitArgs) {
    $out = & git.exe -C $dir @gitArgs 2>&1
    if ($LASTEXITCODE -ne 0) {
        throw "git $($gitArgs -join ' ') 在 $dir 失败: $out"
    }
    return $out
}

function New-Repo([string]$name) {
    $dir = Join-Path $root $name
    New-Item -ItemType Directory -Force -Path $dir | Out-Null
    Invoke-Git $dir @('init', '-q') | Out-Null
    Invoke-Git $dir @('symbolic-ref', 'HEAD', 'refs/heads/main') | Out-Null
    Invoke-Git $dir @('config', 'user.email', 'fixture@gitweave.local') | Out-Null
    Invoke-Git $dir @('config', 'user.name', 'Fixture User') | Out-Null
    Invoke-Git $dir @('config', 'commit.gpgsign', 'false') | Out-Null
    Invoke-Git $dir @('config', 'core.autocrlf', 'false') | Out-Null
    return $dir
}

function Invoke-GitAllowFail([string]$dir, [string[]]$gitArgs) {
    & git.exe -C $dir @gitArgs 2>&1 | Out-Null
}

function Invoke-Commit([string]$dir, [string]$file, [string]$content, [string]$message) {
    Set-Content -Path (Join-Path $dir $file) -Value $content -Encoding utf8
    Invoke-Git $dir @('add', '-A') | Out-Null
    Invoke-Git $dir @('commit', '-q', '-m', $message) | Out-Null
}

# 1. 只有主分支的线性提交
$d = New-Repo '01-linear'
1..5 | ForEach-Object { Invoke-Commit $d 'app.txt' "line $_" "feat: step $_" }

# 2. 两个分支的简单分叉
$d = New-Repo '02-fork'
Invoke-Commit $d 'base.txt' 'base' 'chore: base'
Invoke-Git $d @('checkout', '-q', '-b', 'feature') | Out-Null
Invoke-Commit $d 'f1.txt' 'f1' 'feat: feature 1'
Invoke-Commit $d 'f2.txt' 'f2' 'feat: feature 2'
Invoke-Git $d @('checkout', '-q', 'main') | Out-Null
Invoke-Commit $d 'm1.txt' 'm1' 'feat: main 1'

# 3. 多分支同时存在
$d = New-Repo '03-multi-branch'
Invoke-Commit $d 'base.txt' 'base' 'chore: base'
foreach ($b in @('feature/a', 'feature/b', 'hotfix/x')) {
    Invoke-Git $d @('checkout', '-q', '-b', $b) | Out-Null
    Invoke-Commit $d "$($b -replace '/', '-').txt" $b "feat: $b"
    Invoke-Git $d @('checkout', '-q', 'main') | Out-Null
}

# 4. 可以 Fast-forward
$d = New-Repo '04-fast-forward'
Invoke-Commit $d 'base.txt' 'base' 'chore: base'
Invoke-Git $d @('checkout', '-q', '-b', 'ahead') | Out-Null
Invoke-Commit $d 'a1.txt' 'a1' 'feat: ahead 1'
Invoke-Commit $d 'a2.txt' 'a2' 'feat: ahead 2'
Invoke-Git $d @('checkout', '-q', 'main') | Out-Null

# 5. 需要真正 Merge
$d = New-Repo '05-need-merge'
Invoke-Commit $d 'base.txt' 'base' 'chore: base'
Invoke-Git $d @('checkout', '-q', '-b', 'topic') | Out-Null
Invoke-Commit $d 't1.txt' 't1' 'feat: topic 1'
Invoke-Git $d @('checkout', '-q', 'main') | Out-Null
Invoke-Commit $d 'm1.txt' 'm1' 'feat: main 1'

# 6. 已存在 Merge Commit
$d = New-Repo '06-merge-commit'
Invoke-Commit $d 'base.txt' 'base' 'chore: base'
Invoke-Git $d @('checkout', '-q', '-b', 'topic') | Out-Null
Invoke-Commit $d 't1.txt' 't1' 'feat: topic 1'
Invoke-Git $d @('checkout', '-q', 'main') | Out-Null
Invoke-Commit $d 'm1.txt' 'm1' 'feat: main 1'
Invoke-Git $d @('merge', '-q', '--no-ff', '-m', 'merge: topic into main', 'topic') | Out-Null

# 7. 多父节点的提交（octopus merge）
$d = New-Repo '07-octopus'
Invoke-Commit $d 'base.txt' 'base' 'chore: base'
foreach ($b in @('o1', 'o2')) {
    Invoke-Git $d @('checkout', '-q', '-b', $b) | Out-Null
    Invoke-Commit $d "$b.txt" $b "feat: $b"
    Invoke-Git $d @('checkout', '-q', 'main') | Out-Null
}
Invoke-Commit $d 'main.txt' 'main' 'feat: main'
Invoke-Git $d @('merge', '-q', '--no-ff', '-m', 'merge: octopus', 'o1', 'o2') | Out-Null

# 8. 存在远程跟踪分支
$bare = Join-Path $root '08-remote.git'
& git.exe init -q --bare $bare | Out-Null
$d = New-Repo '08-remote'
Invoke-Commit $d 'base.txt' 'base' 'chore: base'
Invoke-Git $d @('remote', 'add', 'origin', $bare) | Out-Null
Invoke-Git $d @('push', '-q', '-u', 'origin', 'main') | Out-Null
Invoke-Commit $d 'ahead.txt' 'ahead' 'feat: ahead of origin'

# 9. Detached HEAD
$d = New-Repo '09-detached'
Invoke-Commit $d 'a.txt' '1' 'chore: 1'
Invoke-Commit $d 'b.txt' '2' 'feat: 2'
$first = (& git.exe -C $d rev-list --max-parents=0 HEAD).Trim()
Invoke-Git $d @('checkout', '-q', $first) | Out-Null

# 10. 未提交修改
$d = New-Repo '10-dirty'
Invoke-Commit $d 'a.txt' 'original' 'chore: base'
Set-Content -Path (Join-Path $d 'a.txt') -Value 'modified in worktree' -Encoding utf8
Set-Content -Path (Join-Path $d 'staged.txt') -Value 'staged' -Encoding utf8
Invoke-Git $d @('add', 'staged.txt') | Out-Null

# 11. 未解决的 Merge
$d = New-Repo '11-conflict-merge'
Invoke-Commit $d 'shared.txt' "line1`nline2`nline3" 'chore: base'
Invoke-Git $d @('checkout', '-q', '-b', 'topic') | Out-Null
Invoke-Commit $d 'shared.txt' "topic-1`ntopic-2`ntopic-3" 'feat: topic'
Invoke-Git $d @('checkout', '-q', 'main') | Out-Null
Invoke-Commit $d 'shared.txt' "main-1`nmain-2`nmain-3" 'feat: main'
Invoke-GitAllowFail $d @('merge', 'topic')

# 12. 会产生冲突的 Rebase（仅准备状态，不执行）
$d = New-Repo '12-rebase-conflict'
Invoke-Commit $d 'shared.txt' "line1`nline2`nline3" 'chore: base'
Invoke-Git $d @('checkout', '-q', '-b', 'topic') | Out-Null
Invoke-Commit $d 'shared.txt' "topic-1`ntopic-2`ntopic-3" 'feat: topic change'
Invoke-Git $d @('checkout', '-q', 'main') | Out-Null
Invoke-Commit $d 'shared.txt' "main-1`nmain-2`nmain-3" 'feat: main change'

# 13. 已推送的提交
$bare = Join-Path $root '13-published.git'
& git.exe init -q --bare $bare | Out-Null
$d = New-Repo '13-published'
Invoke-Commit $d 'a.txt' '1' 'chore: 1'
Invoke-Git $d @('remote', 'add', 'origin', $bare) | Out-Null
Invoke-Git $d @('push', '-q', '-u', 'origin', 'main') | Out-Null
Invoke-Commit $d 'b.txt' '2' 'feat: 2'
Invoke-Commit $d 'c.txt' '3' 'feat: 3'
Invoke-Git $d @('push', '-q', 'origin', 'main') | Out-Null

# 14. 大量提交与复杂 DAG
$d = New-Repo '14-large-dag'
Invoke-Commit $d 'base.txt' 'base' 'chore: base'
foreach ($i in 1..6) {
    Invoke-Git $d @('checkout', '-q', '-b', "feature/$i", 'main') | Out-Null
    foreach ($j in 1..6) {
        Invoke-Commit $d "f$i-$j.txt" "$i-$j" "feat($i): commit $j"
    }
    Invoke-Git $d @('checkout', '-q', 'main') | Out-Null
    Invoke-Commit $d "main-$i.txt" "$i" "feat: main $i"
    Invoke-Git $d @('merge', '-q', '--no-ff', '-m', "merge: feature/$i", "feature/$i") | Out-Null
}
1..40 | ForEach-Object {
    Invoke-Commit $d 'linear.txt' "step $_" "feat: linear step $_"
}
Invoke-Git $d @('tag', '-a', 'v1.0.0', '-m', 'release 1.0.0') | Out-Null
Invoke-Git $d @('tag', 'lightweight-tag') | Out-Null

Write-Host '已生成测试仓库：'
Get-ChildItem -Directory $root | ForEach-Object { Write-Host "  $($_.Name)" }
