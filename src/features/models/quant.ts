const QUANT_REGEX = /(Q\d+_K(?:_[A-Z]+)?|Q\d+_\d|MXFP\d|IQ\d+_[A-Z0-9]+)/i;

export function extractQuant(filename: string): string | null {
  const m = filename.match(QUANT_REGEX);
  return m && m[1] ? m[1].toUpperCase() : null;
}
