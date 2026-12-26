export function formatRelativeDate(iso: string): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return '';
  const now = new Date();
  const diffMs = now.getTime() - date.getTime();
  const diffMin = Math.floor(diffMs / 60000);
  if (diffMin < 1) return 'NOW';
  if (diffMin < 60) return `${diffMin}M AGO`;
  if (isSameDay(date, now)) {
    return `${String(date.getHours()).padStart(2, '0')}:${String(date.getMinutes()).padStart(2, '0')}`;
  }
  const months = ['JAN', 'FEB', 'MAR', 'APR', 'MAY', 'JUN', 'JUL', 'AUG', 'SEP', 'OCT', 'NOV', 'DEC'];
  return `${months[date.getMonth()]} ${String(date.getDate()).padStart(2, '0')}`;
}

export function isSameDay(a: Date, b: Date): boolean {
  return (
    a.getFullYear() === b.getFullYear() &&
    a.getMonth() === b.getMonth() &&
    a.getDate() === b.getDate()
  );
}

export function readingTimeLabel(wordCount: number): string {
  if (wordCount <= 0) return '0M';
  const mins = Math.max(1, Math.ceil(wordCount / 220));
  return `${mins}M READ`;
}

export function docTypeBadge(docType: string): string {
  if (docType === 'markdown') return 'MD';
  if (docType === 'latex') return 'TEX';
  return 'RICH';
}
