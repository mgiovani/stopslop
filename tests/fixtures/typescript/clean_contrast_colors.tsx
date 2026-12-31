export function Tide({ label, isHigh }: Props) {
  return (
    <main className="border-[#112233]">
      <p className="bg-white text-gray-700">{label}</p>
      <p className={isHigh ? "bg-green-500" : "text-white"}>{label}</p>
      <p className="bg-blue-800 text-blue-100">{label}</p>
      <p className="bg-white text-gray-400"><Wave /></p>
    </main>
  );
}
