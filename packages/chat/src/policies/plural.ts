// Русское склонение по числу (1 файл, 2 файла, 5 файлов).

const RULES = new Intl.PluralRules('ru');

/** forms: [для 1, для 2–4, для 5+]; дробные числа берут форму «2–4» (родительный ед. числа). */
export function plural(n: number, forms: [string, string, string]): string {
  switch (RULES.select(n)) {
    case 'one':
      return forms[0];
    case 'few':
      return forms[1];
    case 'many':
      return forms[2];
    default:
      return forms[1];
  }
}

/** «3 файла». */
export function pluralFiles(n: number): string {
  return `${n} ${plural(n, ['файл', 'файла', 'файлов'])}`;
}
