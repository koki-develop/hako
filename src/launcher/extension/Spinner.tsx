// Eight lines that are fainter one after the other, and turn, as macOS draws it.
export function Spinner() {
  return (
    <svg className="busy" viewBox="0 0 16 16" aria-hidden="true">
      {[0, 45, 90, 135, 180, 225, 270, 315].map((turn, index) => (
        <path
          key={turn}
          d="M8 1.6v3"
          transform={`rotate(${turn} 8 8)`}
          opacity={0.2 + index * 0.11}
        />
      ))}
    </svg>
  );
}
