import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import { createHashRouter, RouterProvider } from "react-router";
import { ErrorState } from "@/components/common";
import { Shell } from "@/components/shell";
import { loadDraft } from "@/lib/draft";
import { NAV } from "@/pages/routes";
import { BenchmarksPage } from "@/pages/benchmarks";
import { BuyingPage } from "@/pages/buying";
import { ComparePage } from "@/pages/compare";
import { DiagnosticsPage } from "@/pages/diagnostics";
import { GuidePage } from "@/pages/guide";
import { OverviewPage } from "@/pages/overview";
import { HardwarePage } from "@/pages/hardware";
import { PhysicalPage } from "@/pages/physical";
import { ReportsPage } from "@/pages/reports";
import { UpgradesPage } from "@/pages/upgrades";
import { SettingsPage } from "@/pages/settings";

const createClient = () =>
  new QueryClient({
    // Everything but the update check is local, so the browser's idea of being online must never pause a query.
    defaultOptions: {
      queries: { networkMode: "always", retry: false, refetchOnWindowFocus: false },
      mutations: { networkMode: "always" },
    },
  });

const pages: Record<string, React.ReactNode> = {
  "/": <OverviewPage />,
  "/guide": <GuidePage />,
  "/hardware": <HardwarePage />,
  "/diagnostics": <DiagnosticsPage />,
  "/benchmarks": <BenchmarksPage />,
  "/buying": <BuyingPage />,
  "/upgrades": <UpgradesPage />,
  "/compare": <ComparePage />,
  "/reports": <ReportsPage />,
  "/physical": <PhysicalPage />,
  "/settings": <SettingsPage />,
};

const router = createHashRouter([
  {
    element: <Shell />,
    children: NAV.flatMap(({ routes }) =>
      routes.map((r) => ({
        path: r.path,
        element: pages[r.path],
        errorElement: <ErrorState error={new Error("This page failed to render. Restart PC Inspect.")} />,
      })),
    ),
  },
]);

export function App() {
  const [client] = useState(createClient);
  useEffect(() => void loadDraft(), []);
  return (
    <QueryClientProvider client={client}>
      <RouterProvider router={router} />
    </QueryClientProvider>
  );
}
