export interface CoverPalette {
  primary: string;
  secondary: string;
}

function boostChannel(c: number): number {
  return Math.min(255, Math.round(c * 0.86 + 40));
}

function rgbToHex(r: number, g: number, b: number): string {
  return (
    "#" +
    [boostChannel(r), boostChannel(g), boostChannel(b)]
      .map((v) => v.toString(16).padStart(2, "0"))
      .join("")
  );
}

function rgbToHue(r: number, g: number, b: number): number {
  const rn = r / 255;
  const gn = g / 255;
  const bn = b / 255;
  const max = Math.max(rn, gn, bn);
  const min = Math.min(rn, gn, bn);
  const d = max - min;
  if (d === 0) return 0;
  let h = 0;
  if (max === rn) h = ((gn - bn) / d) % 6;
  else if (max === gn) h = (bn - rn) / d + 2;
  else h = (rn - gn) / d + 4;
  return (h * 60 + 360) % 360;
}

function hueDistance(a: number, b: number): number {
  const diff = Math.abs(a - b);
  return Math.min(diff, 360 - diff);
}

export async function extractPaletteFromImage(
  src: string | null | undefined
): Promise<CoverPalette | null> {
  if (!src) return null;

  return new Promise((resolve) => {
    const img = new Image();
    img.crossOrigin = "anonymous";
    img.onload = () => {
      try {
        const canvas = document.createElement("canvas");
        canvas.width = 28;
        canvas.height = 28;
        const ctx = canvas.getContext("2d", { willReadFrequently: true });
        if (!ctx) {
          resolve(null);
          return;
        }
        ctx.drawImage(img, 0, 0, 28, 28);
        const { data } = ctx.getImageData(0, 0, 28, 28);

        const candidates: Array<{ r: number; g: number; b: number; hue: number; score: number }> =
          [];

        for (let i = 0; i < data.length; i += 4) {
          const r = data[i];
          const g = data[i + 1];
          const b = data[i + 2];
          const a = data[i + 3];
          if (a < 180) continue;

          const max = Math.max(r, g, b);
          const min = Math.min(r, g, b);
          const sat = max === 0 ? 0 : (max - min) / max;
          const lum = (0.299 * r + 0.587 * g + 0.114 * b) / 255;
          if (lum < 0.12 || lum > 0.92) continue;

          const score = sat * 2.2 + (1 - Math.abs(lum - 0.54));
          if (score >= 0.45) {
            candidates.push({ r, g, b, hue: rgbToHue(r, g, b), score });
          }
        }

        if (candidates.length === 0) {
          resolve(null);
          return;
        }

        candidates.sort((a, b) => b.score - a.score);
        const first = candidates[0];
        const second =
          candidates.find((c) => hueDistance(c.hue, first.hue) >= 34) ??
          candidates.find((c) => hueDistance(c.hue, first.hue) >= 18) ??
          first;

        const primary = rgbToHex(first.r, first.g, first.b);
        const secondary =
          second === first
            ? rgbToHex(
                Math.min(255, Math.round(first.r * 0.75 + 64)),
                Math.min(255, Math.round(first.g * 0.85 + 48)),
                Math.min(255, Math.round(first.b * 1.15 + 32))
              )
            : rgbToHex(second.r, second.g, second.b);

        resolve({ primary, secondary });
      } catch {
        resolve(null);
      }
    };
    img.onerror = () => resolve(null);
    img.src = src;
  });
}
