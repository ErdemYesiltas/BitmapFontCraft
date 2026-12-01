import { useEffect, useState } from 'react';
import type { LoadedFont } from '../fonts/load';
import { GenerateError, generate, type Generated } from './generate';
import type { BitmapSettings } from './settings';

export type GenerateState = { result: Generated | null; error: string | null; busy: boolean };

/** Regenerates 150 ms after the last change; keeps the previous result on screen meanwhile. */
export function useGenerated(font: LoadedFont | null, settings: BitmapSettings, fonts: ReadonlyMap<string, LoadedFont>): GenerateState {
  const [state, setState] = useState<GenerateState>({ result: null, error: null, busy: false });
  useEffect(() => {
    if (!font) return;
    let cancelled = false;
    const timer = setTimeout(() => {
      setState(current => ({ ...current, busy: true }));
      generate(font.font, settings, key => fonts.get(key)?.font).then(
        result => { if (!cancelled) setState({ result, error: null, busy: false }); },
        error => {
          if (!cancelled) setState({ result: null, error: error instanceof GenerateError ? error.code : String(error), busy: false });
        });
    }, 150);
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, [font, settings, fonts]);
  return state;
}
