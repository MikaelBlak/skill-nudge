import { routes } from './routes.js';
import { db } from '../db/models.js';
export function start() { routes(db); }
