# What the receipts that drive an app through UI Automation share. They source this file.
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

# One of several with the same name, by its kind, such as 'ComboBox'.
function Find-Control([string] $Kind, [string] $Name) {
    $type = [System.Windows.Automation.ControlType]::$Kind
    $of_kind = [System.Windows.Automation.PropertyCondition]::new($Automation::ControlTypeProperty, $type)
    $named = [System.Windows.Automation.PropertyCondition]::new($Automation::NameProperty, $Name)
    $script:window.FindFirst($Scope::Descendants, [System.Windows.Automation.AndCondition]::new($of_kind, $named))
}

function Get-PatternOf($Element, [string] $Pattern) {
    $kind = "System.Windows.Automation.${Pattern}Pattern" -as [type]
    $Element.GetCurrentPattern($kind::Pattern)
}

# What describes a text field. The managed client has no name for that property, so this asks the
# COM one, whose methods stand in the order of its interface.
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;

[ComImport, Guid("352ffba8-0973-437c-a61f-f64cafd81df9"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface ICondition { }

[ComImport, Guid("d22108aa-8ac5-49a5-837b-37bbb3d7591e"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface IElement {
    void _1(); void _2();
    IElement FindFirst(int scope, ICondition condition);
    void _4(); void _5(); void _6(); void _7();
    [return: MarshalAs(UnmanagedType.Struct)] object GetCurrentPropertyValue(int property);
}

[ComImport, Guid("30cbe57d-d9d0-452a-ab13-7ac5ac4825ee"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface IClient {
    void _1(); void _2(); void _3();
    IElement ElementFromHandle(IntPtr window);
    void _5(); void _6(); void _7(); void _8(); void _9(); void _10(); void _11(); void _12();
    void _13(); void _14(); void _15(); void _16(); void _17(); void _18(); void _19(); void _20();
    ICondition CreatePropertyCondition(int property, [MarshalAs(UnmanagedType.Struct)] object value);
    void _22();
    ICondition CreateAndCondition(ICondition one, ICondition other);
}

public static class Described {
    const int Name = 30005, ControlType = 30003, FullDescription = 30159, Edit = 50004, Descendants = 4;

    public static string Field(IntPtr window, string name) {
        var kind = Type.GetTypeFromCLSID(new Guid("ff48dba4-60ef-4201-aa87-54103eef594e"));
        var client = (IClient)Activator.CreateInstance(kind);
        var named = client.CreateAndCondition(
            client.CreatePropertyCondition(Name, name), client.CreatePropertyCondition(ControlType, Edit));
        var field = client.ElementFromHandle(window).FindFirst(Descendants, named);
        return (string)field.GetCurrentPropertyValue(FullDescription);
    }
}
'@

function Get-Description([string] $Name) {
    [Described]::Field([IntPtr]$script:window.Current.NativeWindowHandle, $Name)
}

function Get-Pattern([string] $Name, [string] $Pattern) {
    Get-PatternOf (Find-Named $Name) $Pattern
}

function Add-Check([string] $Name, [scriptblock] $Condition) {
    $passed = Test-Until $Condition
    $results.Add([pscustomobject]@{ name = $Name; passed = $passed })
    Write-Host ("{0} {1}" -f ($(if ($passed) { 'ok  ' } else { 'FAIL' })), $Name)
}

# Opens the app, and runs the checks once something in its window has been published.
function Invoke-Receipt([string] $App, [string] $First, [scriptblock] $Checks, [string] $Out, [string] $File) {
    $process = Start-Process -FilePath $App -PassThru
    try {
        $mine = [System.Windows.Automation.PropertyCondition]::new($Automation::ProcessIdProperty, $process.Id)
        $found = Test-Until {
            $script:window = $Automation::RootElement.FindFirst($Scope::Children, $mine)
            $script:window -and (Find-Named $First)
        } 60
        if (-not $found) { throw 'the page did not reach UI Automation' }
        . $Checks
    } finally {
        if (-not $process.HasExited) { $process.Kill() }
    }
    $failed = @($results | Where-Object { -not $_.passed }).Count
    Write-Host "$($results.Count - $failed) of $($results.Count) passed"
    if ($Out) {
        [void](New-Item -ItemType Directory -Force -Path $Out)
        $results | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $Out $File)
    }
    exit [int]($failed -gt 0)
}
