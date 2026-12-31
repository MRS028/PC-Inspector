import {
  ArrowLeftRight,
  ClipboardCheck,
  Cpu,
  FileText,
  Gauge,
  LayoutDashboard,
  ListChecks,
  Settings2,
  ShoppingBag,
  Stethoscope,
  TrendingUp,
  type LucideIcon,
} from "lucide-react";
import type { Text } from "@/lib/i18n";

export interface Route {
  path: string;
  title: Text;
  icon: LucideIcon;
}

export const NAV: { group: Text; routes: Route[] }[] = [
  {
    group: "Inspect",
    routes: [
      { path: "/", title: "Overview", icon: LayoutDashboard },
      { path: "/guide", title: "Easy check", icon: ListChecks },
      { path: "/hardware", title: "Hardware", icon: Cpu },
      { path: "/diagnostics", title: "Diagnostics", icon: Stethoscope },
      { path: "/physical", title: "Physical check", icon: ClipboardCheck },
      { path: "/benchmarks", title: "Benchmarks", icon: Gauge },
    ],
  },
  {
    group: "Decide",
    routes: [
      { path: "/buying", title: "Buying assistant", icon: ShoppingBag },
      { path: "/upgrades", title: "Upgrade advisor", icon: TrendingUp },
      { path: "/compare", title: "Compare", icon: ArrowLeftRight },
    ],
  },
  {
    group: "Keep",
    routes: [
      { path: "/reports", title: "Reports", icon: FileText },
      { path: "/settings", title: "Settings", icon: Settings2 },
    ],
  },
];
