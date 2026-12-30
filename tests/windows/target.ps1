# A window with one control that writes what it holds to a file. Plays the part of "another app".
param($Name, $Kind, $Out, $X = 100)
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$f = New-Object Windows.Forms.Form -Property @{ Text = $Name; StartPosition = 'Manual'; Location = "$X,80"; Size = '420,260'; Font = 'Segoe UI,12' }
$c = if ($Kind -eq 'text') { New-Object Windows.Forms.TextBox -Property @{ Multiline = $true; Dock = 'Fill' } } else { New-Object Windows.Forms.Button -Property @{ Text = 'No field here'; Dock = 'Fill' } }
if ($Kind -eq 'text') { $c.add_TextChanged({ [IO.File]::WriteAllText($Out, $c.Text) }) }
$f.Controls.Add($c); $f.add_Shown({ $f.Activate(); $c.Focus() }); [void]$f.ShowDialog()
