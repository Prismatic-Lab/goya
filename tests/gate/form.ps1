# A plain WinForms window whose focus is NOT a text field: a list view (type-to-select, Enter activates) or a
# button (space/Enter clicks). Logs every key/char/click it receives, so the smoke test can prove Goya sent nothing.
param([string]$Focus, [string]$Log)
Add-Type -AssemblyName System.Windows.Forms
$f = New-Object System.Windows.Forms.Form
$f.Text = "goya-gate-form-$Focus"; $f.Width = 500; $f.Height = 400; $f.StartPosition = 'CenterScreen'
$lv = New-Object System.Windows.Forms.ListView
$lv.View = 'List'; $lv.Dock = 'Fill'
foreach ($n in 'alpha', 'beta', 'gamma', 'notepad', 'calc') { [void]$lv.Items.Add($n) }
$b = New-Object System.Windows.Forms.Button
$b.Text = 'Do not press'; $b.Dock = 'Bottom'; $b.Height = 60
$f.Controls.Add($lv); $f.Controls.Add($b)
Set-Content -Path $Log -Value 'ready'
$lv.Add_KeyPress({ Add-Content -Path $Log -Value "listview char $([int]$_.KeyChar)" })
$lv.Add_KeyDown({ Add-Content -Path $Log -Value "listview key $($_.KeyCode)" })
$lv.Add_ItemActivate({ Add-Content -Path $Log -Value 'listview ACTIVATE' })
$b.Add_KeyDown({ Add-Content -Path $Log -Value "button key $($_.KeyCode)" })
$b.Add_Click({ Add-Content -Path $Log -Value 'button CLICK' })
$f.Add_Shown({ if ($Focus -eq 'button') { $b.Focus() } else { $lv.Focus(); $lv.Items[0].Focused = $true } })
[System.Windows.Forms.Application]::Run($f)
