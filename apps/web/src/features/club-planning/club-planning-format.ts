const pounds = new Intl.NumberFormat(undefined, {
  style: 'currency', currency: 'GBP', maximumFractionDigits: 0
});

export function formatPounds(value: number | null | undefined): string {
  return value == null ? '—' : pounds.format(value);
}

export function parsePlanningAmount(raw: string): number | null {
  const value = Number(raw);
  return /^\d+$/u.test(raw) && Number.isSafeInteger(value) ? value : null;
}
