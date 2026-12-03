import { LocateFixed, RotateCw, ZoomIn, ZoomOut } from 'lucide-react';
import { useI18n } from '../../../lib/i18n';

import { useWarehouseStore } from '../../../hooks/useWarehouseStore';
import { Card, IconButton } from './ui';

export function CameraControls() {
    const { t } = useI18n();
    const send = useWarehouseStore((state) => state.sendCameraCommand);

    return (
        <Card className="absolute top-[88px] right-4 flex flex-col gap-1 p-1.5">
            <IconButton label={t('camera.zoom_in')} onClick={() => send('zoomIn')}>
                <ZoomIn className="size-4.5" />
            </IconButton>
            <IconButton label={t('camera.zoom_out')} onClick={() => send('zoomOut')}>
                <ZoomOut className="size-4.5" />
            </IconButton>
            <div className="mx-2 h-px bg-slate-200" />
            <IconButton label={t('camera.rotate')} onClick={() => send('rotate')}>
                <RotateCw className="size-4.5" />
            </IconButton>
            <IconButton label={t('camera.reset')} onClick={() => send('reset')}>
                <LocateFixed className="size-4.5" />
            </IconButton>
        </Card>
    );
}
