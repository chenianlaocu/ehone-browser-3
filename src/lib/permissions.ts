export interface PermissionDef { feature: string; label: string }
export const PERMISSION_DEFS: PermissionDef[] = [
  { feature: 'camera', label: '摄像头' },
  { feature: 'microphone', label: '麦克风' },
  { feature: 'geolocation', label: '地理位置' },
  { feature: 'notifications', label: '通知' },
  { feature: 'clipboard', label: '剪贴板读取' },
  { feature: 'autoplay', label: '自动播放' },
  { feature: 'other_sensors', label: '其他传感器' },
  { feature: 'file_read_write', label: '文件读写' },
  { feature: 'multiple_downloads', label: '多个自动下载' },
  { feature: 'local_fonts', label: '本地字体' },
]
export function permissionLabel(feature: string): string {
  return PERMISSION_DEFS.find((p) => p.feature === feature)?.label ?? feature
}
export function decisionLabel(decision?: string | null): string {
  if (decision === 'allow') return '允许'
  if (decision === 'deny') return '拒绝'
  return '尚未设置（首次请求默认拒绝）'
}
export function originOfUrl(raw: string): string {
  try { const u = new URL(raw); return u.origin !== 'null' ? u.origin : '' } catch { return '' }
}
