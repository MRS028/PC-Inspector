import {
  Bell,
  CircleAlert,
  CircleCheck,
  Info,
  Languages,
  Search,
  ShieldCheck,
  ShieldOff,
  TriangleAlert,
  X,
} from "lucide-react";
import { AnimatePresence, motion, MotionConfig } from "motion/react";
import { Popover } from "radix-ui";
import { useEffect, useMemo, useState } from "react";
import { NavLink, Outlet, useLocation, useNavigate } from "react-router";
import { cn } from "@/lib/cn";
import { dateTime } from "@/lib/format";
import { useT } from "@/lib/i18n";
import { useInventory } from "@/lib/inventory";
import { useNotifications, type Tone } from "@/lib/notifications";
import { useSearchIndex } from "@/lib/search";
import { useApplyAppearance, useSettings } from "@/lib/settings";
import { NAV } from "@/pages/routes";
import { Tag } from "./common";
import { Button } from "./ui/button";
import { Tooltip, TooltipProvider } from "./ui/controls";
import { Dialog } from "./ui/dialog";
import { UpdateButton } from "./update";

export function Shell() {
  const { settings } = useSettings();
  useApplyAppearance(settings);
  const { pathname } = useLocation();
  return (
    <MotionConfig reducedMotion="user">
      <TooltipProvider delayDuration={300}>
        <div className="grid h-full grid-cols-[208px_1fr]">
          <Sidebar />
          <div className="flex min-h-0 min-w-0 flex-col">
            <Header />
            <main key={pathname} className="min-h-0 flex-1 overflow-y-auto">
              <div className="mx-auto max-w-[1240px] px-7 pt-6 pb-12">
                <Outlet />
              </div>
            </main>
          </div>
        </div>
        <Toasts />
      </TooltipProvider>
    </MotionConfig>
  );
}

function Sidebar() {
  const t = useT();
  return (
    <nav aria-label={t("Main navigation")} className="flex flex-col border-r bg-panel px-3 py-4">
      <div className="mb-5 flex items-center gap-2.5 px-2">
        <img src="/icon.png" alt="" className="size-7" />
        <span className="text-[15px] font-semibold tracking-tight">PC Inspect</span>
      </div>
      {NAV.map(({ group, routes }) => (
        <div key={group} className="mb-5">
          <p className="mb-1 px-2.5 text-[13px] text-muted">{t(group)}</p>
          {routes.map(({ path, title, icon: Icon }) => (
            <NavLink
              key={path}
              to={path}
              end={path === "/"}
              className={({ isActive }) =>
                cn(
                  "mb-0.5 flex h-9 items-center gap-2.5 rounded-md px-2.5 font-medium transition-colors",
                  isActive ? "bg-accent-soft text-accent" : "text-foreground/85 hover:bg-raised",
                )
              }
            >
              <Icon className="size-4.5 shrink-0" />
              <span className="truncate">{t(title)}</span>
            </NavLink>
          ))}
        </div>
      ))}
    </nav>
  );
}

function Header() {
  const t = useT();
  const [searching, setSearching] = useState(false);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setSearching(true);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
  return (
    <header className="flex h-14 shrink-0 items-center justify-between gap-4 border-b bg-panel px-7">
      <button
        type="button"
        onClick={() => setSearching(true)}
        className="flex h-9 w-full max-w-80 items-center gap-2.5 rounded-md border bg-raised px-3 text-muted hover:border-muted/50"
      >
        <Search className="size-4" />
        <span className="truncate">{t("Search pages and hardware")}</span>
        <kbd className="ml-auto font-sans text-xs">Ctrl K</kbd>
      </button>
      <div className="flex items-center gap-2">
        <UpdateButton />
        <LanguageSwitch />
        <AccessIndicator />
        <NotificationMenu />
      </div>
      <SearchDialog open={searching} onClose={() => setSearching(false)} />
    </header>
  );
}

/** Always in reach, because people who need the other language cannot read the settings page. */
function LanguageSwitch() {
  const { settings, update } = useSettings();
  if (!settings) return null;
  const [language, name] = settings.language === "bn" ? (["en", "English"] as const) : (["bn", "বাংলা"] as const);
  return (
    <Button variant="ghost" lang={language} onClick={() => update({ language })}>
      <Languages />
      {name}
    </Button>
  );
}

function AccessIndicator() {
  const t = useT();
  const { data } = useInventory();
  if (!data) return null;
  return data.elevated ? (
    <Tag icon={<ShieldCheck />} text={t("Administrator")} className="bg-accent-soft text-accent" />
  ) : (
    <Tooltip text={t("Running without administrator rights. SATA drive health needs them; everything else works.")}>
      <span tabIndex={0}>
        <Tag icon={<ShieldOff />} text={t("Standard access")} />
      </span>
    </Tooltip>
  );
}

const TONE: Record<Tone, { icon: typeof Info; className: string }> = {
  good: { icon: CircleCheck, className: "text-good" },
  warn: { icon: TriangleAlert, className: "text-warn" },
  bad: { icon: CircleAlert, className: "text-bad" },
  info: { icon: Info, className: "text-accent" },
};

function NotificationMenu() {
  const t = useT();
  const { items, markRead, clear } = useNotifications();
  const unread = items.filter((n) => !n.read).length;
  return (
    <Popover.Root onOpenChange={(open) => open && markRead()}>
      <Popover.Trigger asChild>
        <Button variant="ghost" size="icon" className="relative" aria-label={t("Notifications")}>
          <Bell />
          {unread > 0 && (
            <span className="absolute top-1 right-1 min-w-4 rounded-full bg-accent px-1 text-[11px] leading-4 text-accent-foreground">
              {unread}
            </span>
          )}
        </Button>
      </Popover.Trigger>
      <Popover.Portal>
        <Popover.Content align="end" sideOffset={8} className="z-50 w-80 rounded-lg border bg-panel shadow-xl">
          <div className="flex items-center justify-between border-b px-4 py-2.5">
            <span className="font-semibold">{t("Notifications")}</span>
            {items.length > 0 && (
              <Button variant="ghost" size="sm" onClick={clear}>
                {t("Clear")}
              </Button>
            )}
          </div>
          <ul className="max-h-80 overflow-y-auto">
            {items.length === 0 && <li className="px-4 py-6 text-center text-muted">{t("Nothing to report.")}</li>}
            {items.map((n) => {
              const { icon: Icon, className } = TONE[n.tone];
              return (
                <li key={n.id} className="flex gap-3 border-b px-4 py-3 last:border-b-0">
                  <Icon className={cn("mt-0.5 size-4 shrink-0", className)} />
                  <div className="min-w-0">
                    <p className="font-medium break-words">{n.title}</p>
                    {n.body && <p className="break-words text-muted">{n.body}</p>}
                    <p className="text-[13px] text-muted">{dateTime(n.at)}</p>
                  </div>
                </li>
              );
            })}
          </ul>
        </Popover.Content>
      </Popover.Portal>
    </Popover.Root>
  );
}

function Toasts() {
  const t = useT();
  const { items, dismiss } = useNotifications();
  return (
    <div aria-live="polite" className="fixed right-5 bottom-5 z-50 flex w-80 flex-col gap-2">
      <AnimatePresence>
        {items
          .filter((n) => n.toast)
          .slice(0, 3)
          .map((n) => {
            const { icon: Icon, className } = TONE[n.tone];
            return (
              <motion.div
                key={n.id}
                layout
                initial={{ opacity: 0, y: 12 }}
                animate={{ opacity: 1, y: 0 }}
                exit={{ opacity: 0 }}
                transition={{ duration: 0.18 }}
                className="flex items-start gap-3 rounded-lg border bg-panel p-3 shadow-xl"
              >
                <Icon className={cn("mt-0.5 size-4.5 shrink-0", className)} />
                <div className="min-w-0 flex-1">
                  <p className="font-medium break-words">{n.title}</p>
                  {n.body && <p className="break-words text-muted">{n.body}</p>}
                </div>
                <button type="button" aria-label={t("Dismiss")} onClick={() => dismiss(n.id)}>
                  <X className="size-4 text-muted" />
                </button>
              </motion.div>
            );
          })}
      </AnimatePresence>
    </div>
  );
}

function SearchDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const t = useT();
  const navigate = useNavigate();
  const index = useSearchIndex();
  const [query, setQuery] = useState("");
  const [active, setActive] = useState(0);
  const results = useMemo(() => {
    const words = query.toLowerCase().split(/\s+/).filter(Boolean);
    const hits = index.filter((e) => {
      const text = `${e.title} ${e.detail}`.toLowerCase();
      return words.every((w) => text.includes(w));
    });
    return hits.slice(0, 10);
  }, [query, index]);
  const close = () => {
    setQuery("");
    setActive(0);
    onClose();
  };
  const go = (path: string | undefined) => {
    if (!path) return;
    close();
    void navigate(path);
  };
  return (
    <Dialog open={open} onClose={close} title={t("Search")} className="top-[14%] max-w-xl translate-y-0">
      <input
        autoFocus
        value={query}
        aria-label={t("Search pages and hardware")}
        placeholder={t("Search pages and hardware")}
        onChange={(e) => {
          setQuery(e.target.value);
          setActive(0);
        }}
        onKeyDown={(e) => {
          if (e.key === "ArrowDown") setActive((i) => Math.min(i + 1, results.length - 1));
          else if (e.key === "ArrowUp") setActive((i) => Math.max(i - 1, 0));
          else if (e.key === "Enter") go(results[active]?.path);
          else return;
          e.preventDefault();
        }}
        className="mb-3 h-10 w-full rounded-md border bg-raised px-3"
      />
      <ul>
        {results.length === 0 && <li className="px-3 py-4 text-muted">{t("No match. Try a part name or a page.")}</li>}
        {results.map((r, i) => (
          <li key={`${r.path}${r.title}${i}`}>
            <button
              type="button"
              onClick={() => go(r.path)}
              onMouseEnter={() => setActive(i)}
              className={cn("w-full rounded-md px-3 py-2 text-left", i === active && "bg-accent-soft")}
            >
              <span className="block truncate font-medium">{r.title}</span>
              <span className="block truncate text-[13px] text-muted">{r.detail}</span>
            </button>
          </li>
        ))}
      </ul>
    </Dialog>
  );
}
