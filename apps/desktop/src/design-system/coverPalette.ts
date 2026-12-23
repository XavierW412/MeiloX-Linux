import { useEffect, useState } from 'react';

export type CoverPalette = [string, string, string, string];

const paletteCache = new Map<string, CoverPalette>();

function clamp(v: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, v));
}

function rgbToHex(r: number, g: number, b: number): string {
  const toHex = (n: number) => clamp(Math.round(n), 0, 255).toString(16).padStart(2, '0');
  return `#${toHex(r)}${toHex(g)}${toHex(b)}`;
}

/** Adjusts sampled cover RGB into rich atmospheric tones suitable for Liquid Glass refraction. */
function stylizeSwatch(r: number, g: number, b: number, darken: number): string {
  const avg = (r + g + b) / 3;
  // Boost saturation moderately so covers don't wash out into muddy grey.
  const sat = 1.32;
  const sr = clamp(avg + (r - avg) * sat, 18, 225);
  const sg = clamp(avg + (g - avg) * sat, 18, 225);
  const sb = clamp(avg + (b - avg) * sat, 18, 225);
  return rgbToHex(sr * darken, sg * darken, sb * darken);
}

/** Extracts 4 real quadrant colors from album artwork via an offscreen 24x24 canvas. */
export function useCoverPalette(artworkUri: string | undefined, fallback: CoverPalette): CoverPalette {
  const fallbackKey = fallback.join(',');
  const [palette, setPalette] = useState<CoverPalette>(() =>
    artworkUri && paletteCache.has(artworkUri) ? paletteCache.get(artworkUri)! : fallback,
  );

  useEffect(() => {
    const fallbackTuple = fallbackKey.split(',') as CoverPalette;
    const updateIfChanged = (next: CoverPalette) => {
      setPalette((prev) => (prev.join(',') === next.join(',') ? prev : next));
    };

    if (!artworkUri) {
      updateIfChanged(fallbackTuple);
      return;
    }
    const cached = paletteCache.get(artworkUri);
    if (cached) {
      updateIfChanged(cached);
      return;
    }
    updateIfChanged(fallbackTuple);

    if (typeof Image === 'undefined' || typeof document === 'undefined') return;
    let cancelled = false;
    const img = new Image();
    img.crossOrigin = 'anonymous';
    img.onload = () => {
      if (cancelled) return;
      try {
        const size = 24;
        const canvas = document.createElement('canvas');
        canvas.width = size;
        canvas.height = size;
        const ctx = canvas.getContext('2d', { willReadFrequently: true });
        if (!ctx) return;
        ctx.drawImage(img, 0, 0, size, size);
        const { data } = ctx.getImageData(0, 0, size, size);

        const sampleQuadrant = (x0: number, y0: number, x1: number, y1: number, darken: number) => {
          let r = 0;
          let g = 0;
          let b = 0;
          let count = 0;
          for (let y = y0; y < y1; y++) {
            for (let x = x0; x < x1; x++) {
              const idx = (y * size + x) * 4;
              if (data[idx + 3] < 64) continue;
              r += data[idx];
              g += data[idx + 1];
              b += data[idx + 2];
              count += 1;
            }
          }
          if (count === 0) return fallbackTuple[0];
          return stylizeSwatch(r / count, g / count, b / count, darken);
        };

        const extracted: CoverPalette = [
          sampleQuadrant(0, 0, 12, 12, 0.82),
          sampleQuadrant(12, 0, 24, 12, 0.78),
          sampleQuadrant(0, 12, 12, 24, 0.62),
          sampleQuadrant(12, 12, 24, 24, 0.54),
        ];
        paletteCache.set(artworkUri, extracted);
        updateIfChanged(extracted);
      } catch {
        // Cross-origin image without CORS headers cleanly keeps fallback palette.
      }
    };
    img.src = artworkUri;

    return () => {
      cancelled = true;
    };
  }, [artworkUri, fallbackKey]);

  return palette;
}
