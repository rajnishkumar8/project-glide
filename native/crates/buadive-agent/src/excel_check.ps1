# Fixed, read-only probe. Only numeric constraints cross the process boundary.
$ErrorActionPreference = 'Stop'
$excel = [Runtime.InteropServices.Marshal]::GetActiveObject('Excel.Application')
$expected = [long]$env:GLIDE_EXCEL_HWND
if ($expected -eq 0 -or $excel.ActiveWindow.Hwnd -ne $expected) { throw 'Workbook changed' }
$sheet = $excel.ActiveSheet
$rows = [int]$env:GLIDE_EXCEL_ROWS
$cols = [int]$env:GLIDE_EXCEL_COLS
if ($rows -lt 1 -or $cols -lt 1 -or [long]$rows * $cols -gt 100000) { throw 'Invalid bounds' }
$used = $sheet.UsedRange
$origin = $used.Cells.Item(1,1)
$region = $origin.CurrentRegion
$actualRows = $region.Rows.Count
$actualCols = $region.Columns.Count
$filled = 0
$formulas = 0
if ($actualRows -ge $rows -and $actualCols -ge $cols) {
    $range = $origin.Resize($rows,$cols)
    $filled = $excel.WorksheetFunction.CountA($range)
    if ($env:GLIDE_EXCEL_FORMULAS -eq '1') {
        foreach ($value in $range.Formula) {
            if ($value -is [string] -and $value.StartsWith('=')) { $formulas++ }
        }
    }
}
if ($excel.ActiveWindow.Hwnd -ne $expected -or $excel.ActiveSheet.Name -ne $sheet.Name) { throw 'Sheet changed' }
Write-Output "$actualRows $actualCols $filled $formulas"
