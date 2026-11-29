/** Quote cells and stop spreadsheet formula execution from untrusted values. */
export function csvCell(value: string | number | null | undefined): string {
  let text = value == null ? '' : String(value);
  let start = 0;
  while (start < text.length && text.charCodeAt(start) <= 32) start += 1;
  if (start < text.length && '=+@-'.includes(text.charAt(start))) text = "'" + text;
  return '"' + text.replaceAll('"', '""') + '"';
}

export function encodeCsv(rows: readonly (readonly (string | number | null | undefined)[])[]): string {
  return '\uFEFF' + rows.map(row => row.map(csvCell).join(',')).join('\r\n') + '\r\n';
}

/** Shared path-safe base for local roster report downloads. */
export function rosterReportFilename(fileName: string, suffix: string): string {
  const base = fileName.replace(/\.[^.]+$/u, '').replace(/[^a-zA-Z0-9_-]+/gu, '-')
    .replace(/^-+|-+$/gu, '').slice(0, 48) || 'roster';
  return 'ManagerHub-' + base + '-' + suffix + '.csv';
}
