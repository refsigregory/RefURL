import app from './app';
import { env } from './config/env';
import logger from './utils/logger';

const server = app.listen(env.PORT, () => {
  logger.info(`express-api listening on port ${env.PORT} (${env.NODE_ENV})`);
});

const shutdown = (signal: string) => {
  logger.info(`${signal} received, shutting down`);
  server.close(() => {
    logger.info('server closed');
    process.exit(0);
  });
};

process.on('SIGTERM', () => shutdown('SIGTERM'));
process.on('SIGINT', () => shutdown('SIGINT'));
