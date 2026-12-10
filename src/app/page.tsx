'use client';

import { useEffect, useState } from 'react';
import dynamic from 'next/dynamic';
import { host } from '@/lib/engine/host';
import { useUi } from '@/hooks/useHost';
import Hud from '@/components/hud/Hud';
import PanelsDock from '@/components/panels/PanelsDock';
import CopilotDock from '@/components/copilot/CopilotDock';
import SelectionCard from '@/components/hud/SelectionCard';
import LaunchScreen from '@/components/hud/LaunchScreen';

const WorldCanvas = dynamic(() => import('@/components/world/WorldCanvas'), {
  ssr: false,
});

export default function Home() {
  const ui = useUi();
  const [launched, setLaunched] = useState(false);
  const [seedInput, setSeedInput] = useState('1337');
  const [civCount, setCivCount] = useState(5);

  useEffect(() => {
    return () => {
      // keep the engine alive across HMR but clean on unmount of the page
    };
  }, []);

  const launch = async () => {
    setLaunched(true);
    const seed = BigInt(
      (Number(seedInput) || 1337) >>> 0 || Math.floor(Math.random() * 2 ** 31),
    );
    await host.launch(seed, civCount, 4000);
  };

  if (!launched || ui.error) {
    return (
      <main className="relative h-full w-full">
        <WorldCanvas />
        <LaunchScreen
          seedInput={seedInput}
          setSeedInput={setSeedInput}
          civCount={civCount}
          setCivCount={setCivCount}
          onLaunch={launch}
          error={ui.error}
          launching={launched && !ui.error && !ui.ready}
        />
      </main>
    );
  }

  return (
    <main className="relative h-full w-full overflow-hidden">
      <WorldCanvas />
      <Hud />
      <PanelsDock />
      <SelectionCard />
      <CopilotDock />
    </main>
  );
}
