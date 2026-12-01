import {
  Application, BitmapFont, BitmapText, Cache, CanvasSource, Container, Graphics, Sprite, Text, Texture,
  bitmapFontTextParser, bitmapFontXMLStringParser,
} from 'pixi.js';
import { useCallback, useEffect, useImperativeHandle, useRef, useState, type Ref } from 'react';
import { exporters } from './exporters';
import type { Generated } from './generate';
import type { BitmapChar } from './model';

export interface StageControls {
  fit(): void;
  actualSize(): void;
  zoomBy(factor: number): void;
}

export type StageTool = 'move' | 'hand' | 'zoom';

interface Resources {
  key: string;
  font: BitmapFont;
  textures: Texture[];
}

let fontCounter = 0;
const margin = 24;
const gap = 40;

/**
 * Pixi scene with the preview text and the atlas pages. The text is drawn by Pixi's own
 * BMFont parser and BitmapText from the `.fnt` that would be exported, so what you see is the file.
 * Wheel zooms around the pointer, drag pans, hovering an atlas glyph reports it.
 */
export function PixiStage({ result, text, format, tool, controls, onHover, onZoom, onMove, onPick }: {
  result: Generated | null; text: string; format: 'xml' | 'text'; tool: StageTool; controls: Ref<StageControls>;
  onHover(char: BitmapChar | null): void; onZoom(zoom: number): void;
  /** A click (no drag) on an atlas glyph with the Hand tool. */
  onPick(char: BitmapChar): void;
  /** Move tool drag, in output pixels since the drag began. */
  onMove(phase: 'start' | 'move' | 'end', dx: number, dy: number): void;
}) {
  const zoomListener = useRef(onZoom);
  zoomListener.current = onZoom;
  const moveListener = useRef(onMove);
  moveListener.current = onMove;
  const pickListener = useRef(onPick);
  pickListener.current = onPick;
  const toolRef = useRef(tool);
  toolRef.current = tool;
  const host = useRef<HTMLDivElement>(null);
  const [app, setApp] = useState<Application | null>(null);
  const world = useRef(new Container());
  const view = useRef({ zoom: 1, x: margin, y: margin });
  const resources = useRef<Resources | null>(null);
  const pages = useRef<{ sprite: Sprite; page: number }[]>([]);
  const hover = useRef(new Graphics());
  const fitted = useRef(false);

  const draw = useCallback(() => {
    if (!app) return;
    const { zoom, x, y } = view.current;
    world.current.scale.set(zoom);
    world.current.position.set(x, y);
    // Crisp texels when magnified, smooth when shrunk.
    for (const texture of resources.current?.textures ?? []) texture.source.scaleMode = zoom >= 1 ? 'nearest' : 'linear';
    app.render();
    zoomListener.current(zoom);
  }, [app]);

  const fit = useCallback(() => {
    if (!app) return;
    const bounds = world.current.getLocalBounds();
    const width = Math.max(1, bounds.width);
    const height = Math.max(1, bounds.height);
    const zoom = Math.min(4, (app.screen.width - margin * 2) / width, (app.screen.height - margin * 2) / height);
    view.current = { zoom: Math.max(0.05, zoom), x: margin, y: margin };
    draw();
  }, [app, draw]);

  useImperativeHandle(controls, () => ({
    fit,
    actualSize() {
      view.current = { zoom: 1, x: margin, y: margin };
      draw();
    },
    zoomBy(factor: number) {
      if (!app) return;
      const x = app.screen.width / 2;
      const y = app.screen.height / 2;
      const { zoom } = view.current;
      const next = Math.min(32, Math.max(0.05, zoom * factor));
      view.current = { zoom: next, x: x - ((x - view.current.x) / zoom) * next, y: y - ((y - view.current.y) / zoom) * next };
      draw();
    },
  }), [app, fit, draw]);

  // One Application for the component's lifetime; rendering is on demand, no ticker.
  useEffect(() => {
    const application = new Application();
    const element = host.current!;
    let alive = true;
    const ready = application.init({
      preference: 'webgl', backgroundAlpha: 0, antialias: false, autoStart: false,
      width: element.clientWidth || 1, height: element.clientHeight || 1,
      resolution: devicePixelRatio, autoDensity: true,
    });
    void ready.then(() => {
      if (!alive) return;
      element.appendChild(application.canvas);
      application.stage.addChild(world.current);
      setApp(application);
    });
    return () => {
      alive = false;
      void ready.then(() => {
        application.stage.removeChildren();
        application.destroy({ removeView: true });
      });
    };
  }, []);

  useEffect(() => {
    if (!app) return;
    const element = host.current!;
    const observer = new ResizeObserver(() => {
      app.renderer.resize(Math.max(1, element.clientWidth), Math.max(1, element.clientHeight));
      draw();
    });
    observer.observe(element);
    return () => observer.disconnect();
  }, [app, draw]);

  // Font and page textures, rebuilt for each generated result.
  useEffect(() => {
    if (!app || !result) return;
    const key = `bitmapfontcraft-${++fontCounter}`;
    const textures = result.pages.map(page => new Texture({ source: new CanvasSource({ resource: page }) }));
    const source = exporters[format].write(result.data);
    const data = format === 'xml' ? bitmapFontXMLStringParser.parse(source) : bitmapFontTextParser.parse(source);
    data.fontFamily = key;
    const font = new BitmapFont({ data, textures });
    Cache.set(`${key}-bitmap`, font);
    resources.current = { key, font, textures };
    return () => {
      Cache.remove(`${key}-bitmap`);
      font.destroy();
      if (resources.current?.key === key) resources.current = null;
    };
  }, [app, result, format]);

  // Layout: preview text on top, every atlas page below it with a label and a frame.
  useEffect(() => {
    const current = resources.current;
    if (!app || !result || !current) return;
    const container = world.current;
    for (const child of container.removeChildren()) if (child !== hover.current) child.destroy();
    pages.current = [];
    const preview = new BitmapText({
      text: text || ' ',
      style: { fontFamily: current.key, fontSize: current.font.baseMeasurementFontSize, fill: 0xffffff },
    });
    container.addChild(preview);
    let y = Math.ceil(preview.height) + gap;
    for (const [index, page] of result.data.pages.entries()) {
      const texture = current.textures[index];
      const label = new Text({
        text: `${page.file}  ${texture.width}×${texture.height}`,
        style: { fontFamily: 'system-ui, sans-serif', fontSize: 12, fill: 0x9497a3 },
      });
      label.position.set(0, y);
      y += 20;
      const frame = new Graphics().rect(-0.5, y - 0.5, texture.width + 1, texture.height + 1).stroke({ width: 1, color: 0x6b6f7b, alpha: 0.6 });
      const sprite = new Sprite(texture);
      sprite.position.set(0, y);
      container.addChild(label, frame, sprite);
      pages.current.push({ sprite, page: index });
      y += texture.height + gap;
    }
    hover.current.clear();
    container.addChild(hover.current);
    if (!fitted.current) {
      fitted.current = true;
      fit();
    } else {
      draw();
    }
  }, [app, result, text, format, fit, draw]);

  useEffect(() => {
    if (!app || !result) return;
    const element = host.current!;
    let drag: { x: number; y: number } | null = null;
    let moving: { x: number; y: number } | null = null;
    let press: { x: number; y: number } | null = null;

    const point = (event: { clientX: number; clientY: number }) => {
      const box = element.getBoundingClientRect();
      return { x: event.clientX - box.left, y: event.clientY - box.top };
    };
    /** The atlas glyph under a stage point, and where its page sits. */
    const glyphAt = (at: { x: number; y: number }) => {
      const { zoom, x, y } = view.current;
      const wx = (at.x - x) / zoom;
      const wy = (at.y - y) / zoom;
      for (const { sprite, page } of pages.current) {
        const lx = wx - sprite.x;
        const ly = wy - sprite.y;
        if (lx < 0 || ly < 0 || lx >= sprite.width || ly >= sprite.height) continue;
        const char = result.data.chars.find(item => item.page === page && item.width &&
          lx >= item.x && ly >= item.y && lx < item.x + item.width && ly < item.y + item.height);
        if (char) return { char, origin: { x: sprite.x, y: sprite.y } };
      }
      return null;
    };
    const zoomAt = (x: number, y: number, factor: number) => {
      const { zoom } = view.current;
      const next = Math.min(32, Math.max(0.05, zoom * factor));
      view.current = { zoom: next, x: x - ((x - view.current.x) / zoom) * next, y: y - ((y - view.current.y) / zoom) * next };
      draw();
    };
    const wheel = (event: WheelEvent) => {
      event.preventDefault();
      const { x, y } = point(event);
      zoomAt(x, y, Math.exp(-event.deltaY * 0.0015));
    };
    const down = (event: PointerEvent) => {
      const at = point(event);
      if (toolRef.current === 'zoom') {
        zoomAt(at.x, at.y, event.altKey ? 0.5 : 2);
        return;
      }
      element.setPointerCapture(event.pointerId);
      if (toolRef.current === 'move') {
        moving = at;
        moveListener.current('start', 0, 0);
      } else {
        drag = at;
        press = at;
      }
    };
    const up = (event: PointerEvent) => {
      if (moving) moveListener.current('end', 0, 0);
      const at = point(event);
      const picked = press && Math.hypot(at.x - press.x, at.y - press.y) < 3 ? glyphAt(at) : null;
      if (picked) pickListener.current(picked.char);
      press = null;
      drag = null;
      moving = null;
      if (element.hasPointerCapture(event.pointerId)) element.releasePointerCapture(event.pointerId);
    };
    const move = (event: PointerEvent) => {
      const at = point(event);
      if (moving) {
        const { zoom } = view.current;
        moveListener.current('move', (at.x - moving.x) / zoom, (at.y - moving.y) / zoom);
        return;
      }
      if (drag) {
        view.current = { ...view.current, x: view.current.x + at.x - drag.x, y: view.current.y + at.y - drag.y };
        drag = at;
        draw();
        return;
      }
      const found = glyphAt(at);
      hover.current.clear();
      if (found) {
        hover.current.rect(found.origin.x + found.char.x, found.origin.y + found.char.y, found.char.width, found.char.height)
          .stroke({ width: 1 / view.current.zoom, color: 0xff3b8b });
      }
      onHover(found?.char ?? null);
      draw();
    };
    const leave = () => {
      hover.current.clear();
      onHover(null);
      draw();
    };
    element.addEventListener('wheel', wheel, { passive: false });
    element.addEventListener('pointerdown', down);
    element.addEventListener('pointerup', up);
    element.addEventListener('pointercancel', up);
    element.addEventListener('pointermove', move);
    element.addEventListener('pointerleave', leave);
    return () => {
      element.removeEventListener('wheel', wheel);
      element.removeEventListener('pointerdown', down);
      element.removeEventListener('pointerup', up);
      element.removeEventListener('pointercancel', up);
      element.removeEventListener('pointermove', move);
      element.removeEventListener('pointerleave', leave);
    };
  }, [app, result, draw, onHover]);

  return <div ref={host} className={`stage-host ${tool}`} />;
}
