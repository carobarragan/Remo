import { useRef } from "react";

interface DeliveryCodeInputProps {
  value: string;
  onChange: (v: string) => void;
}

export default function DeliveryCodeInput({ value, onChange }: DeliveryCodeInputProps) {
  const refs = [useRef<HTMLInputElement>(null), useRef<HTMLInputElement>(null), useRef<HTMLInputElement>(null), useRef<HTMLInputElement>(null)];
  const digits = value.padEnd(4, " ").split("").slice(0, 4);

  function handleChange(index: number, char: string) {
    const filtered = char.replace(/\D/g, "").slice(0, 1);
    const arr = [...digits.map((d) => d.trim())];
    arr[index] = filtered;
    onChange(arr.join(""));
    if (filtered && index < 3) refs[index + 1].current?.focus();
  }

  function handleKeyDown(index: number, e: React.KeyboardEvent) {
    if (e.key === "Backspace" && !digits[index].trim() && index > 0) {
      refs[index - 1].current?.focus();
    }
  }

  return (
    <div className="to-code-inputs">
      {digits.map((d, i) => (
        <input
          key={i}
          ref={refs[i]}
          className="to-code-digit"
          type="tel"
          inputMode="numeric"
          maxLength={1}
          value={d.trim()}
          onChange={(e) => handleChange(i, e.target.value)}
          onKeyDown={(e) => handleKeyDown(i, e)}
        />
      ))}
    </div>
  );
}
