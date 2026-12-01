import { bmfontText } from './bmfontText';
import { bmfontXml } from './bmfontXml';

export const exporters = { xml: bmfontXml, text: bmfontText } as const;
