import { useCallback, useRef, useState } from 'react';

export interface Step<T> {
  label: string;
  value: T;
}

interface Timeline<T> {
  steps: Step<T>[];
  index: number;
}

/** Edits with the same label this close together are one step, like dragging a slider. */
const MERGE_MS = 600;
const LIMIT = 100;

/**
 * Undo/redo over immutable snapshots. Each change is a labelled step; a burst of the same kind of
 * change merges into one. Travel to any step; a new change after an undo drops the steps ahead.
 */
export function useHistory<T>(initial: T, initialLabel: string) {
  const [timeline, setTimeline] = useState<Timeline<T>>({ steps: [{ label: initialLabel, value: initial }], index: 0 });
  const last = useRef({ at: 0, label: '' });

  const set = useCallback((value: T, label: string) => {
    const now = Date.now();
    const merge = last.current.label === label && now - last.current.at < MERGE_MS;
    last.current = { at: now, label };
    setTimeline(({ steps, index }) => {
      const kept = steps.slice(0, index + 1);
      if (merge && index > 0) kept[kept.length - 1] = { label, value };
      else kept.push({ label, value });
      const trimmed = kept.slice(-LIMIT);
      return { steps: trimmed, index: trimmed.length - 1 };
    });
  }, []);

  const go = useCallback((index: number) => {
    last.current = { at: 0, label: '' };
    setTimeline(current => ({ ...current, index: Math.max(0, Math.min(current.steps.length - 1, index)) }));
  }, []);

  /** Starts a new history, e.g. when a document is opened. */
  const reset = useCallback((value: T, label: string) => {
    last.current = { at: 0, label: '' };
    setTimeline({ steps: [{ label, value }], index: 0 });
  }, []);

  return {
    value: timeline.steps[timeline.index].value,
    steps: timeline.steps,
    index: timeline.index,
    set,
    go,
    reset,
    undo: () => go(timeline.index - 1),
    redo: () => go(timeline.index + 1),
    canUndo: timeline.index > 0,
    canRedo: timeline.index < timeline.steps.length - 1,
  };
}
