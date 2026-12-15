import "./globals.css";
export const metadata = {
  title: "FORMRAUM · Möbel & Leuchten",
  description: "Möbel für Wohnräume, Esszimmer und Homeoffice. Ein Demo-Shop von mstack.",
  robots: { index: false, follow: false },
};
export default function Layout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="de-AT">
      <body>{children}</body>
    </html>
  );
}
