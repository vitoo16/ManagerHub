export function formatCurrencyGbp(amount: number | null | undefined): string {
  if (amount == null) return '—';
  return `£${amount.toLocaleString()}`;
}
