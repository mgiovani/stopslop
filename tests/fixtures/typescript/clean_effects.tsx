export function Pier() {
  return (
    <main>
      <a className="transition-colors" href="/dover">Dover</a>
      <img className="hover:opacity-90" src="/pier.jpg" alt="Pier" />
      <aside className="border-l pl-4">Neap tide</aside>
      <i className="bg-gradient-to-r from-teal-500" />
      <motion.p initial={{ opacity: 0 }}>Spring tide</motion.p>
      <Waves />
      <b>Waves → shore</b>
      <i className="size-2 rounded-full bg-green-600" />
      <Loader className="animate-spin" />
      <div className="border-t-4 p-2">Low water</div>
    </main>
  );
}
