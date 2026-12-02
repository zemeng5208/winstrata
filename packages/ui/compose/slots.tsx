import type { ReactNode } from 'react'
import { FadeDown } from '../vendor/amicro/fade-down'
import { FadeIn } from '../vendor/amicro/fade-in'
import { FadeUp } from '../vendor/amicro/fade-up'
import { ScaleIn } from '../vendor/amicro/scale-in'
import { SlideLeft } from '../vendor/amicro/slide-left'
import { SlideRight } from '../vendor/amicro/slide-right'
import { TiltCard } from '../vendor/amicro/tilt-card'
import { ZoomIn } from '../vendor/amicro/zoom-in'
import { Switch } from '../vendor/shadcn-admin/src/components/ui/switch'
import { InkSwitch, MomentsLoader } from './moments'
import type { UiStyle } from './types'

export function MotionEntrance({
  entrance,
  children,
}: {
  entrance: UiStyle['entrance']
  children: ReactNode
}) {
  switch (entrance) {
    case 'fade-up':
      return <FadeUp duration={0.32}>{children}</FadeUp>
    case 'fade-down':
      return <FadeDown duration={0.32}>{children}</FadeDown>
    case 'scale-in':
      return <ScaleIn duration={0.28}>{children}</ScaleIn>
    case 'slide-left':
      return <SlideLeft duration={0.32}>{children}</SlideLeft>
    case 'slide-right':
      return <SlideRight duration={0.32}>{children}</SlideRight>
    case 'zoom-in':
      return <ZoomIn duration={0.28}>{children}</ZoomIn>
    case 'none':
      return <>{children}</>
    case 'fade-in':
    default:
      return <FadeIn duration={0.32}>{children}</FadeIn>
  }
}

export function HoverCardFrame({
  hover,
  className = '',
  children,
}: {
  hover: UiStyle['hover']
  className?: string
  children: ReactNode
}) {
  if (hover === 'tilt-card') {
    return (
      <TiltCard
        maxTilt={6}
        className={`!aspect-auto !max-w-none w-full ${className}`}
        cardClassName='!bg-transparent !border-0 !p-0 !shadow-none !block !h-auto'
      >
        {children}
      </TiltCard>
    )
  }
  return <div className={`ws-hover-frame ${className}`}>{children}</div>
}

export function SmartSwitch({
  switchStyle,
  checked,
  dark,
  label,
  onChange,
}: {
  switchStyle: UiStyle['switchStyle']
  checked: boolean
  dark: boolean
  label: string
  onChange: (checked: boolean) => void
}) {
  if (switchStyle === 'switch') {
    return (
      <Switch
        checked={checked}
        aria-label={label}
        onCheckedChange={onChange}
      />
    )
  }
  return <InkSwitch checked={checked} dark={dark} label={label} onChange={onChange} />
}

export function SmartLoader({
  loaderKey,
  dark,
  size = 56,
  label,
}: {
  loaderKey: string
  dark: boolean
  size?: number
  label: string
}) {
  return <MomentsLoader loaderKey={loaderKey} dark={dark} size={size} label={label} />
}
