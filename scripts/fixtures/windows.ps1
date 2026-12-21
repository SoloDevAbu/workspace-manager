# Standalone test process. Two real top-level windows and one hidden decoy.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms
$first = New-Object System.Windows.Forms.Form
$first.Text = 'Detection fixture'
$second = New-Object System.Windows.Forms.Form
$second.Text = ''
$hidden = New-Object System.Windows.Forms.Form
$null = $hidden.Handle
$first.Show()
$second.Show()
[Console]::WriteLine('READY')
[System.Windows.Forms.Application]::Run()
