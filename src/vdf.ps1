# --- vdf.ps1: reading and splicing one value in Steam's text VDF files ------------------------
# Only the value that changes is touched; the rest of the file stays byte for byte as it was.

function ConvertFrom-VdfString([string]$Quoted) {
    $inner = $Quoted.Substring(1, $Quoted.Length - 2)
    [regex]::Replace($inner, '\\(.)', { param($m) $m.Groups[1].Value })
}

function ConvertTo-VdfString([string]$Value) {
    '"' + ($Value -replace '\\', '\\' -replace '"', '\"') + '"'
}

# Walks the file and finds, for the key path $Path (case-insensitive):
#   ParentClose  index of the '}' closing the block at $Path minus its last key (or -1)
#   BlockClose   index of the '}' closing the block at $Path (or -1)
#   Value        the match of the quoted value of key $Key inside that block (or $null)
function Find-VdfBlock([string]$Text, [string[]]$Path, [string]$Key) {
    $result = @{ ParentClose = -1; BlockClose = -1; Value = $null }
    $stack = New-Object System.Collections.Generic.List[string]
    $pendingKey = $null
    $tokens = [regex]::Matches($Text, '"(?:[^"\\]|\\.)*"|[{}]')
    foreach ($t in $tokens) {
        $v = $t.Value
        if ($v -eq '{') {
            if ($null -ne $pendingKey) { $stack.Add($pendingKey); $pendingKey = $null } else { $stack.Add('') }
        } elseif ($v -eq '}') {
            if ($stack.Count -eq $Path.Count -and (Test-VdfPath $stack $Path)) { $result.BlockClose = $t.Index }
            if ($stack.Count -eq $Path.Count - 1 -and (Test-VdfPath $stack $Path[0..($Path.Count - 2)])) { $result.ParentClose = $t.Index }
            if ($stack.Count -gt 0) { $stack.RemoveAt($stack.Count - 1) }
            $pendingKey = $null
        } elseif ($null -eq $pendingKey) {
            $pendingKey = ConvertFrom-VdfString $v
        } else {
            if ($pendingKey -ieq $Key -and $stack.Count -eq $Path.Count -and (Test-VdfPath $stack $Path)) { $result.Value = $t }
            $pendingKey = $null
        }
    }
    $result
}

function Test-VdfPath($Stack, [string[]]$Path) {
    for ($i = 0; $i -lt $Path.Count; $i++) { if ($Stack[$i] -ine $Path[$i]) { return $false } }
    $true
}

function Get-LineIndent([string]$Text, [int]$Index) {
    $start = $Text.LastIndexOf("`n", [Math]::Max(0, $Index - 1)) + 1
    $Text.Substring($start, $Index - $start) -replace '[^\t ].*$', ''
}

# Returns the current value of $Key in block $Path, or $null.
function Get-VdfValue([string]$Text, [string[]]$Path, [string]$Key) {
    $f = Find-VdfBlock $Text $Path $Key
    if ($f.Value) { ConvertFrom-VdfString $f.Value.Value } else { $null }
}

# Returns the text with $Key in block $Path set to $Value, creating the key (and the last block of
# the path) when missing. Throws if even the parent block is missing.
# Pass $Found (from Find-VdfBlock on the same text) to skip walking the file again.
function Set-VdfValue([string]$Text, [string[]]$Path, [string]$Key, [string]$Value, $Found = $null) {
    $f = if ($Found) { $Found } else { Find-VdfBlock $Text $Path $Key }
    $q = ConvertTo-VdfString $Value
    $nl = if ($Text.Contains("`r`n")) { "`r`n" } else { "`n" }
    if ($f.Value) {
        return $Text.Substring(0, $f.Value.Index) + $q + $Text.Substring($f.Value.Index + $f.Value.Length)
    }
    if ($f.BlockClose -ge 0) {
        $indent = Get-LineIndent $Text $f.BlockClose
        $lineStart = $f.BlockClose - $indent.Length
        $line = "$indent`t" + (ConvertTo-VdfString $Key) + "`t`t" + $q + $nl
        return $Text.Substring(0, $lineStart) + $line + $Text.Substring($lineStart)
    }
    if ($f.ParentClose -ge 0) {
        $indent = Get-LineIndent $Text $f.ParentClose
        $lineStart = $f.ParentClose - $indent.Length
        $i = "$indent`t"
        $block = $i + (ConvertTo-VdfString $Path[-1]) + $nl + $i + '{' + $nl +
                 "$i`t" + (ConvertTo-VdfString $Key) + "`t`t" + $q + $nl + $i + '}' + $nl
        return $Text.Substring(0, $lineStart) + $block + $Text.Substring($lineStart)
    }
    throw "Block $($Path[0..($Path.Count - 2)] -join '/') not found"
}
