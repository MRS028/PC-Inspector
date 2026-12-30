import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { createHashRouter, RouterProvider } from "react-router";
import { ErrorState } from "@/components/common";
import { Shell } from "@/components/shell";
import { NAV } from "@/pages/routes";
import { Pending } from "@/pages/pending";
import { SettingsPage } from "@/pages/settings";

const client = new QueryClient({
  // Everything is local, so the browser's idea of being online must never pause a query.
  defaultOptions: {
    queries: { networkMode: "always", retry: false, refetchOnWindowFocus: false },
    mutations: { networkMode: "always" },
  },
});

const pages: Record<string, React.ReactNode> = { "/settings": <SettingsPage /> };

const router = createHashRouter([
  {
    element: <Shell />,
    children: NAV.flatMap(({ routes }) =>
      routes.map((r) => ({
        path: r.path,
        element: pages[r.path] ?? <Pending title={r.title} />,
        errorElement: <ErrorState error={new Error("This page failed to render. Restart PC Inspect.")} />,
      })),
    ),
  },
]);

export function App() {
  return (
    <QueryClientProvider client={client}>
      <RouterProvider router={router} />
    </QueryClientProvider>
  );
}
