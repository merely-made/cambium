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
