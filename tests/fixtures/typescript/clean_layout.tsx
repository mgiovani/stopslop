export function Harbor({ tides }: Props) {
  return (
    <main>
      <h1>Tide tables</h1>
      <h2>Spring tide</h2>
      <section>
        {tides.map((tide) => (
          <Card key={tide.id}>{tide.name}</Card>
        ))}
      </section>
      <div>
        <div className="size-10 rounded-full bg-muted"><Moon /></div>
        <h3>Moon phase</h3>
      </div>
      <b>01</b>
      <p className="rounded bg-muted px-2">Dover</p>
    </main>
  );
}
