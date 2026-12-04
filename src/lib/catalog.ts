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

export interface PackMeta {
  icon: LucideIcon;
  tintVar: string;
  softVar: string;
}

export const PACK_META: Record<Pack, PackMeta> = {
  core: { icon: MonitorCog, tintVar: "--pack-core", softVar: "--pack-core-soft" },
  browser: { icon: Globe, tintVar: "--pack-browser", softVar: "--pack-browser-soft" },
  dev: { icon: SquareTerminal, tintVar: "--pack-dev", softVar: "--pack-dev-soft" },
  app: { icon: Boxes, tintVar: "--pack-app", softVar: "--pack-app-soft" },
  cloud: { icon: Cloud, tintVar: "--pack-cloud", softVar: "--pack-cloud-soft" },
  virt: { icon: HardDrive, tintVar: "--pack-virt", softVar: "--pack-virt-soft" },
};

export { PACK_ORDER };
