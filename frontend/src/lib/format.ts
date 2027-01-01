const number = (digits: number) =>
  new Intl.NumberFormat("uk-UA", { minimumFractionDigits: digits, maximumFractionDigits: digits });
const one = number(1);
const whole = number(0);

export const percent = (value: number) => `${one.format(value)} %`;
export const megabytes = (bytes: number) => `${whole.format(bytes / 1024 / 1024)} МБ`;

export function duration(seconds: number): string {
  const minutes = Math.floor(seconds / 60);
  if (minutes < 1) return "менше хвилини";
  const hours = Math.floor(minutes / 60);
  return hours ? `${hours} год ${minutes % 60} хв` : `${minutes} хв`;
}
