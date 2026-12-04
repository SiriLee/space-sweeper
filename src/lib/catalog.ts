import {
  Boxes,
  Cloud,
  Globe,
  HardDrive,
  MonitorCog,
  SquareTerminal,
  type LucideIcon,
} from "lucide-react";
import type { Pack } from "../types";
import { PACK_ORDER } from "./order";

/**
 * Category metadata. Categories are intentionally monochrome: the icon shape
 * carries the meaning, and the single teal accent is reserved for actions and
 * selection, not for decoration.
 */
export interface PackMeta {
  icon: LucideIcon;
}

export const PACK_META: Record<Pack, PackMeta> = {
  core: { icon: MonitorCog },
  browser: { icon: Globe },
  dev: { icon: SquareTerminal },
  app: { icon: Boxes },
  cloud: { icon: Cloud },
  virt: { icon: HardDrive },
};

export { PACK_ORDER };
