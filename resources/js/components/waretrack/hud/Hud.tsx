import { CameraControls } from './CameraControls';
import { InspectorCard } from './InspectorCard';
import { InteriorBanner } from './InteriorBanner';
import { KpiCards } from './KpiCards';
import { MissionTracking } from './MissionTracking';
import { NoticeToasts } from './NoticeToasts';
import { OperationsPanel } from './OperationsPanel';
import { OrdersPanel } from './OrdersPanel';
import { TopBar } from './TopBar';

/** The overlay ignores the pointer everywhere but its cards, so the scene stays draggable around them. */
export function Hud() {
    return (
        <div className="pointer-events-none absolute inset-0">
            <TopBar />
            <KpiCards />
            <CameraControls />
            <InteriorBanner />
            <InspectorCard />
            <OrdersPanel />
            <MissionTracking />
            <OperationsPanel />
            <NoticeToasts />
        </div>
    );
}
