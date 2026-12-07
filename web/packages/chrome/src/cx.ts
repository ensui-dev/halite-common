/** Joins class names, skipping empty ones (React Aria's className props need a string). */
export function cx(...names: (string | false | null | undefined)[]): string {
  return names.filter(Boolean).join(" ");
}
