export function Harbor(props: Props) {
  return (
    <main className="h-dvh">
      <h1 className="text-7xl">Tide tables</h1>
      <p>Every small harbor on the coast keeps its own tide table, copied by hand each spring from the port office.</p>
      <img src="/pier.jpg" alt="" />
      <img {...props} />
      <button aria-label="Close"><X size={16} /></button>
      <button onClick={show}><X size={16} /> Close</button>
      <a className="focus:outline-none focus:ring-2" href="/hythe">Hythe</a>
      <a href="#top">Up</a>
      <div className="z-50">Menu</div>
    </main>
  );
}
