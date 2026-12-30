import { copyFileSync } from 'node:fs';
import { join } from 'node:path';
import { withVerifiedKit } from '../../../scripts/brand.mjs';

// Only the local preview uses the kit while redistribution is pending.
withVerifiedKit(process.env.FENNEC_BRAND_KIT, directory => {
  for (const size of [16, 32, 180, 192, 512]) {
    const name = size + '.png';
    copyFileSync(
      join(directory, 'icons', 'insights', name),
      join(import.meta.dirname, 'dist', 'insights', name)
    );
  }
});
