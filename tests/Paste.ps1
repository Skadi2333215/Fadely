param([Parameter(Mandatory)][uint32]$Sequence)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Windows.Forms
Add-Type @"
using System.Runtime.InteropServices;
public class FadelyCheck {
 [DllImport("user32.dll")] public static extern uint GetClipboardSequenceNumber();
 [DllImport("user32.dll")] public static extern System.IntPtr GetForegroundWindow();
}
"@
if([FadelyCheck]::GetClipboardSequenceNumber() -ne $Sequence){throw 'clipboard changed, leaving it alone'}
$bitmap=[Windows.Forms.Clipboard]::GetImage()
if(!$bitmap){throw 'No bitmap'}
try {
    if($bitmap.Width -ne 150 -or $bitmap.Height -ne 90 -or $bitmap.GetPixel(50,30).ToArgb() -ne [Drawing.Color]::Teal.ToArgb()){throw 'pixel mismatch'}
    "clipboard 150x90 teal OK"
} finally {$bitmap.Dispose()}
$form=[Windows.Forms.Form]::new()
$form.Text='Fadely · Ctrl+V'
$box=[Windows.Forms.RichTextBox]::new()
$box.Dock='Fill'
$form.Controls.Add($box)
try {
    $form.Show()
    $form.Activate()
    [void]$box.Focus()
    [Windows.Forms.Application]::DoEvents()
    if([FadelyCheck]::GetForegroundWindow() -ne $form.Handle -or !$box.Focused){throw 'test window not focused'}
    if([FadelyCheck]::GetClipboardSequenceNumber() -ne $Sequence){throw 'clipboard changed'}
    [Windows.Forms.SendKeys]::SendWait('^v')
    [Windows.Forms.Application]::DoEvents()
    for($i=0;$i -lt 25;$i++){[Windows.Forms.Application]::DoEvents();Start-Sleep -Milliseconds 20}
    "length $($box.TextLength) formats $([Windows.Forms.Clipboard]::GetDataObject().GetFormats() -join ' ')"
    if($box.Rtf -notmatch '\\(pict|object)'){throw "paste failed, RTF length $($box.Rtf.Length)"}
    "Ctrl+V image OK, RTF length $($box.Rtf.Length), sequence $([FadelyCheck]::GetClipboardSequenceNumber())"
} finally {$form.Dispose()}

