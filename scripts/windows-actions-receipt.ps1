[CmdletBinding()]
param(
    [Parameter(Mandatory)] [string] $App,
    [string] $Out
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes

$Automation = [System.Windows.Automation.AutomationElement]
$Scope = [System.Windows.Automation.TreeScope]
$results = [System.Collections.Generic.List[object]]::new()

function Test-Until([scriptblock] $Condition, [int] $Seconds = 5) {
    $end = (Get-Date).AddSeconds($Seconds)
    do {
        if (& $Condition) { return $true }
        Start-Sleep -Milliseconds 50
    } while ((Get-Date) -lt $end)
    $false
}

function Find-Named([string] $Name) {
    $named = [System.Windows.Automation.PropertyCondition]::new($Automation::NameProperty, $Name)
    $script:window.FindFirst($Scope::Descendants, $named)
}

function Get-Pattern([string] $Name, [string] $Pattern) {
    $kind = "System.Windows.Automation.${Pattern}Pattern" -as [type]
    (Find-Named $Name).GetCurrentPattern($kind::Pattern)
}

function Get-Said {
    $all = $script:window.FindAll($Scope::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
    $names = @($all | ForEach-Object { $_.Current.Name })
    @($names | Where-Object { $_ -match '^\d+ [a-z]' })
}

function Add-Check([string] $Name, [scriptblock] $Condition) {
    $passed = Test-Until $Condition
    $results.Add([pscustomobject]@{ name = $Name; passed = $passed })
    Write-Host ("{0} {1}" -f ($(if ($passed) { 'ok  ' } else { 'FAIL' })), $Name)
}

function Test-Heard([string] $Text) {
    [bool] (Get-Said | Where-Object { $_.EndsWith($Text) })
}

function Test-Shown([string] $Name) {
    $row = Find-Named $Name
    $list = [System.Windows.Automation.TreeWalker]::ControlViewWalker.GetParent($row)
    $list.Current.BoundingRectangle.Contains($row.Current.BoundingRectangle)
}

function Get-Units([string] $Name, [string] $Unit) {
    $range = (Get-Pattern $Name 'Text').DocumentRange.Clone()
    $range.MoveEndpointByRange('End', $range, 'Start')
    $range.ExpandToEnclosingUnit($Unit)
    do {
        $boxes = $range.GetBoundingRectangles()
        [pscustomobject]@{ text = $range.GetText(-1); boxes = $boxes }
    } while ($range.Move($Unit, 1) -eq 1 -and $range.GetText(-1))
}

# AccessKit's text ranges have no FindText.
function Find-Word([string] $Name, [string] $Word) {
    $range = (Get-Pattern $Name 'Text').DocumentRange.Clone()
    $range.MoveEndpointByRange('End', $range, 'Start')
    $range.ExpandToEnclosingUnit('Word')
    while ($range.GetText(-1).Trim() -cne $Word) {
        if ($range.Move('Word', 1) -ne 1) { throw "no '$Word' in $Name" }
    }
    $range
}

function Test-Inside([string] $Name, [string] $Word) {
    $field = (Find-Named $Name).Current.BoundingRectangle
    $field.Contains((Find-Word $Name $Word).GetBoundingRectangles()[0])
}

function Get-Selected([string] $Name) {
    $ranges = (Get-Pattern $Name 'Text').GetSelection()
    if ($ranges.Count) { $ranges[0].GetText(-1).Trim() } else { '' }
}

function Get-Everything {
    $all = $script:window.FindAll($Scope::Subtree, [System.Windows.Automation.Condition]::TrueCondition)
    foreach ($element in $all) {
        $element.Current.Name
        $element.Current.HelpText
        foreach ($pattern in 'Value', 'Text') {
            $kind = "System.Windows.Automation.${pattern}Pattern" -as [type]
            $found = $null
            if ($element.TryGetCurrentPattern($kind::Pattern, [ref] $found)) {
                if ($pattern -eq 'Value') { $found.Current.Value } else { $found.DocumentRange.GetText(-1) }
            }
        }
    }
}

$process = Start-Process -FilePath $App -PassThru
try {
    $mine = [System.Windows.Automation.PropertyCondition]::new($Automation::ProcessIdProperty, $process.Id)
    $script:window = $null
    $found = Test-Until {
        $script:window = $Automation::RootElement.FindFirst($Scope::Children, $mine)
        $script:window -and (Find-Named 'Save')
    } 60
    if (-not $found) { throw 'the page did not reach UI Automation' }

    (Get-Pattern 'Save' 'Invoke').Invoke()
    Add-Check 'Invoke reaches the click handler' { Test-Heard 'save clicked' }

    (Find-Named 'Copies').SetFocus()
    Add-Check 'SetFocus moves focus' { (Find-Named 'Copies').Current.HasKeyboardFocus }

    Add-Check 'a closed disclosure says so' {
        (Get-Pattern 'Details' 'ExpandCollapse').Current.ExpandCollapseState -eq 'Collapsed'
    }
    (Get-Pattern 'Details' 'ExpandCollapse').Expand()
    Add-Check 'Expand opens it' { Test-Heard 'details open' }
    Add-Check 'and the state follows' {
        (Get-Pattern 'Details' 'ExpandCollapse').Current.ExpandCollapseState -eq 'Expanded'
    }
    (Get-Pattern 'Details' 'ExpandCollapse').Collapse()
    Add-Check 'Collapse closes it' { Test-Heard 'details closed' }

    (Get-Pattern 'Branch' 'ExpandCollapse').Expand()
    Add-Check 'Expand opens a branch that takes no click' { Test-Heard 'branch open' }
    (Get-Pattern 'Branch' 'ExpandCollapse').Collapse()
    Add-Check 'and Collapse closes it' { Test-Heard 'branch closed' }

    (Find-Named 'Gain').SetFocus()
    Add-Check 'a custom-painted control takes focus' { (Find-Named 'Gain').Current.HasKeyboardFocus }
    (Get-Pattern 'Gain' 'RangeValue').SetValue(0.5)
    Add-Check 'a value reaches a custom-painted control' { Test-Heard 'gain Commit 0.50' }
    Add-Check 'and is read back' { (Get-Pattern 'Gain' 'RangeValue').Current.Value -eq 0.5 }

    (Get-Pattern 'Name' 'Value').SetValue('hi')
    Add-Check 'text reaches a field' { (Get-Pattern 'Name' 'Value').Current.Value -eq 'hi' }

    $accent = "e$([char]0x301)"
    $coder = [char]::ConvertFromUtf32(0x1F469) + [char]0x200D + [char]::ConvertFromUtf32(0x1F4BB)
    $japan = -join [char[]](0x65E5, 0x672C)
    $shalom = -join [char[]](0x5E9, 0x5DC, 0x5D5, 0x5DD)
    $first = "Caf$accent $coder $japan`n"
    $long = 'This line is long enough to wrap in its field.'
    $notes = "$first$shalom abc`n$long`n`nThe end"
    $field = (Find-Named 'Notes').Current.BoundingRectangle
    $whole = (Get-Pattern 'Notes' 'Text').DocumentRange.GetText(-1)
    Add-Check 'a text field is read whole' { $whole -ceq $notes }

    $letters = @(Get-Units 'Notes' 'Character')
    Add-Check 'and by letter' { (-join $letters.text) -ceq $notes }
    Add-Check 'an accent and a joined emoji stay with their letter' {
        $letters.text -ccontains $accent -and $letters.text -ccontains $coder
    }
    $cafe = @($letters[0..3] | ForEach-Object { $_.boxes[0] })
    Add-Check 'letters stand side by side inside the field' {
        $inside = @($cafe | Where-Object { $_.Width -gt 0 -and $field.Contains($_) }).Count -eq 4
        $steps = @(1..3 | Where-Object { [math]::Abs($cafe[$_].Left - $cafe[$_ - 1].Right) -lt 1.5 })
        $inside -and $steps.Count -eq 3
    }
    $hebrew = @($letters | Where-Object { $shalom.Contains($_.text) } | ForEach-Object { $_.boxes[0] })
    Add-Check 'Hebrew letters run to the left' {
        $hebrew.Count -eq 4 -and @(1..3 | Where-Object { $hebrew[$_].Left -lt $hebrew[$_ - 1].Left }).Count -eq 3
    }

    $words = @(Get-Units 'Notes' 'Word')
    Add-Check 'by word' {
        (-join $words.text) -ceq $notes -and @($words.text | ForEach-Object Trim) -ccontains 'enough'
    }
    $lines = @(Get-Units 'Notes' 'Line')
    Add-Check 'and by painted line, the long one in several' {
        (-join $lines.text) -ceq $notes -and $lines[0].text -ceq $first -and $lines.Count -gt 5
    }
    Add-Check 'each line below the last' {
        $painted = @($lines | Where-Object { $_.boxes.Count -and -not $_.boxes[0].IsEmpty })
        $tops = @($painted | ForEach-Object { $_.boxes[0].Top })
        $tops.Count -ge 4 -and @(1..($tops.Count - 1) | Where-Object { $tops[$_] -le $tops[$_ - 1] }).Count -eq 0
    }

    (Find-Named 'Notes').SetFocus()
    (Find-Word 'Notes' 'enough').Select()
    Add-Check 'a selection made from outside moves the caret' { (Get-Selected 'Notes') -ceq 'enough' }
    (Find-Word 'Notes' "Caf$accent").ScrollIntoView($true)
    Add-Check 'the first line scrolls into view' {
        (Test-Inside 'Notes' "Caf$accent") -and -not (Test-Inside 'Notes' 'end')
    }
    (Find-Word 'Notes' 'end').ScrollIntoView($false)
    Add-Check 'and so does the last' { Test-Inside 'Notes' 'end' }

    Add-Check 'a read-only field says so' { (Get-Pattern 'Code' 'Value').Current.IsReadOnly }
    try { (Get-Pattern 'Code' 'Value').SetValue('changed') } catch { }
    Start-Sleep -Milliseconds 300
    Add-Check 'and keeps its text' { (Get-Pattern 'Code' 'Value').Current.Value -ceq 'CAT-014' }

    Add-Check 'a password field says so' { (Find-Named 'Password').Current.IsPassword }
    $everything = @(Get-Everything)
    Add-Check 'and what was typed there is nowhere to be read' {
        $everything -ccontains 'CAT-014' -and -not ($everything -match 'correct|horse')
    }

    Add-Check 'the last row starts outside its list' { (Test-Shown 'Row 1') -and -not (Test-Shown 'Row 30') }
    (Get-Pattern 'Row 30' 'ScrollItem').ScrollIntoView()
    Add-Check 'ScrollIntoView brings it in' { (Test-Shown 'Row 30') -and -not (Test-Shown 'Row 1') }

    Add-Check 'a disabled control says so' { -not (Find-Named 'Locked').Current.IsEnabled }
    $refused = $false
    try { (Get-Pattern 'Locked' 'Invoke').Invoke() } catch { $refused = $true }
    Start-Sleep -Milliseconds 300
    Add-Check 'and does nothing' { -not (Test-Heard 'locked clicked') }
    Write-Host "     Invoke on it was refused: $refused"
    Add-Check 'an inert control is not there' { -not (Find-Named 'Behind') }
} finally {
    if (-not $process.HasExited) { $process.Kill() }
}

$failed = @($results | Where-Object { -not $_.passed }).Count
Write-Host "$($results.Count - $failed) of $($results.Count) passed"
if ($Out) {
    [void](New-Item -ItemType Directory -Force -Path $Out)
    $results | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $Out 'windows-actions.json')
}
exit [int]($failed -gt 0)
