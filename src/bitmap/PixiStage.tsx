import {
  Application, BitmapFont, BitmapText, Cache, CanvasSource, Container, Graphics, Sprite, Text, Texture, bitmapFontTextParser,
} from 'pixi.js';
import { useCallback, useEffect, useImperativeHandle, useRef, useState, type Ref } from 'react';
import { bmfontText } from './exporters/bmfontText';
import type { Generated } from './generate';
import type { BitmapChar } from './model';

export interface StageControls {
  fit(): void;
  actualSize(): void;
}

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
export function PixiStage({ result, text, controls, onHover }: {
  result: Generated | null; text: string; controls: Ref<StageControls>; onHover(char: BitmapChar | null): void;
}) {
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
  }), [fit, draw]);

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
    const data = bitmapFontTextParser.parse(bmfontText.write(result.data));
    data.fontFamily = key;
    const font = new BitmapFont({ data, textures });
    Cache.set(`${key}-bitmap`, font);
    resources.current = { key, font, textures };
    return () => {
      Cache.remove(`${key}-bitmap`);
      font.destroy();
      if (resources.current?.key === key) resources.current = null;
    };
  }, [app, result]);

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
  }, [app, result, text, fit, draw]);

  useEffect(() => {
    if (!app || !result) return;
    const element = host.current!;
    let drag: { x: number; y: number } | null = null;

    const point = (event: { clientX: number; clientY: number }) => {
      const box = element.getBoundingClientRect();
      return { x: event.clientX - box.left, y: event.clientY - box.top };
    };
    const wheel = (event: WheelEvent) => {
      event.preventDefault();
      const { x, y } = point(event);
      const { zoom } = view.current;
      const next = Math.min(32, Math.max(0.05, zoom * Math.exp(-event.deltaY * 0.0015)));
      view.current = {
        zoom: next,
        x: x - ((x - view.current.x) / zoom) * next,
        y: y - ((y - view.current.y) / zoom) * next,
      };
      draw();
    };
    const down = (event: PointerEvent) => {
      drag = point(event);
      element.setPointerCapture(event.pointerId);
    };
    const up = (event: PointerEvent) => {
      drag = null;
      if (element.hasPointerCapture(event.pointerId)) element.releasePointerCapture(event.pointerId);
    };
    const move = (event: PointerEvent) => {
      const at = point(event);
      if (drag) {
        view.current = { ...view.current, x: view.current.x + at.x - drag.x, y: view.current.y + at.y - drag.y };
        drag = at;
        draw();
        return;
      }
      const { zoom, x, y } = view.current;
      const wx = (at.x - x) / zoom;
      const wy = (at.y - y) / zoom;
      let found: BitmapChar | null = null;
      let origin = { x: 0, y: 0 };
      for (const { sprite, page } of pages.current) {
        const lx = wx - sprite.x;
        const ly = wy - sprite.y;
        if (lx < 0 || ly < 0 || lx >= sprite.width || ly >= sprite.height) continue;
        found = result.data.chars.find(char => char.page === page && char.width &&
          lx >= char.x && ly >= char.y && lx < char.x + char.width && ly < char.y + char.height) ?? null;
        origin = { x: sprite.x, y: sprite.y };
      }
      hover.current.clear();
      if (found) {
        hover.current.rect(origin.x + found.x, origin.y + found.y, found.width, found.height)
          .stroke({ width: 1 / zoom, color: 0xff3b8b });
      }
      onHover(found);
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

  return <div ref={host} className="stage-host" />;
}
