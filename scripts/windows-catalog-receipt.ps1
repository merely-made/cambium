# The component catalog, operated through UI Automation from a process of its own.
[CmdletBinding()]
param(
    [Parameter(Mandatory)] [string] $App,
    [string] $Out
)

. (Join-Path $PSScriptRoot 'windows-automation.ps1')

function Get-State([string] $Kind, [string] $Name) {
    (Get-PatternOf (Find-Control $Kind $Name) 'ExpandCollapse').Current.ExpandCollapseState
}

function Test-Focus([string] $Kind, [string] $Name) {
    (Find-Control $Kind $Name).Current.HasKeyboardFocus
}

$checks = {
    Add-Check 'a closed disclosure says so' { (Get-State 'Button' 'Node details') -eq 'Collapsed' }
    (Get-PatternOf (Find-Control 'Button' 'Node details') 'ExpandCollapse').Expand()
    Add-Check 'Expand opens it' { (Get-State 'Button' 'Node details') -eq 'Expanded' }
    (Get-PatternOf (Find-Control 'Button' 'Node details') 'ExpandCollapse').Collapse()
    Add-Check 'and Collapse closes it' { (Get-State 'Button' 'Node details') -eq 'Collapsed' }

    Add-Check 'a select box has no list while it is closed' { -not (Find-Control 'List' 'Rendering mode') }
    (Get-PatternOf (Find-Control 'ComboBox' 'Rendering mode') 'ExpandCollapse').Expand()
    Add-Check 'Expand opens its list' { Find-Control 'List' 'Rendering mode' }
    Add-Check 'the option that is chosen says so' {
        (Get-PatternOf (Find-Control 'ListItem' 'Balanced') 'SelectionItem').Current.IsSelected
    }
    (Get-PatternOf (Find-Control 'ListItem' 'Detailed') 'SelectionItem').Select()
    Add-Check 'Select picks another' {
        (Get-PatternOf (Find-Control 'ComboBox' 'Rendering mode') 'Value').Current.Value -ceq 'Detailed'
    }
    Add-Check 'and closes the list' { (Get-State 'ComboBox' 'Rendering mode') -eq 'Collapsed' }

    (Get-PatternOf (Find-Control 'Edit' 'Single line') 'Value').SetValue('graphshell')
    Add-Check 'text reaches a field' {
        (Get-PatternOf (Find-Control 'Edit' 'Single line') 'Value').Current.Value -ceq 'graphshell'
    }
    Add-Check 'a field with a mistake says what is wrong' {
        (Get-Description 'Email') -ceq 'Add the part after the @.'
    }
    (Get-PatternOf (Find-Control 'Edit' 'Email') 'Value').SetValue('ada@example.org')
    Add-Check 'until that is put right' { -not (Get-Description 'Email') }

    $zoom = Get-PatternOf (Find-Control 'Slider' 'Zoom') 'RangeValue'
    $wanted = $zoom.Current.Value + $zoom.Current.SmallChange
    $zoom.SetValue($wanted)
    Add-Check 'a slider goes on by a step' {
        $value = (Get-PatternOf (Find-Control 'Slider' 'Zoom') 'RangeValue').Current.Value
        [Math]::Abs($value - $wanted) -lt 0.001
    }

    (Get-PatternOf (Find-Control 'Button' 'Rename the note') 'Invoke').Invoke()
    Add-Check 'a dialog opens with the focus in its field' { Test-Focus 'Edit' 'Name of the note' }
    Add-Check 'what is behind it is not there' { -not (Find-Control 'Slider' 'Zoom') }
    (Get-PatternOf (Find-Control 'Edit' 'Name of the note') 'Value').SetValue('Lichen')
    (Get-PatternOf (Find-Control 'Button' 'Rename') 'Invoke').Invoke()
    Add-Check 'its button closes it' { -not (Find-Control 'Edit' 'Name of the note') }
    Add-Check 'and the focus goes back' { Test-Focus 'Button' 'Rename the note' }

    (Get-PatternOf (Find-Control 'CheckBox' 'Wrap lines') 'Toggle').Toggle()
    Add-Check 'Toggle checks a box' {
        (Get-PatternOf (Find-Control 'CheckBox' 'Wrap lines') 'Toggle').Current.ToggleState -eq 'On'
    }
    (Get-PatternOf (Find-Control 'TabItem' 'Links') 'SelectionItem').Select()
    Add-Check 'Select shows another tab' {
        (Get-PatternOf (Find-Control 'TabItem' 'Links') 'SelectionItem').Current.IsSelected
    }
}

Invoke-Receipt $App 'Node details' $checks $Out 'windows-catalog.json'
