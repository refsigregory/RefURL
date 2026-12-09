import express, { Application, Request, Response } from 'express';
import cors from 'cors';
import helmet from 'helmet';
import morgan from 'morgan';
import dotenv from 'dotenv';

// Load environment variables first
dotenv.config();

import { env } from './config/env';
import logger from './utils/logger';
import { errorHandler } from './middleware/errorHandler';
import { NotFoundError } from './types/errors';
import {
  limiter,
  compressionMiddleware,
  securityHeaders,
} from './middleware/security';
import routes from './routes';

// Create Express application
const app: Application = express();

// Read the client IP from X-Forwarded-For only when a proxy in front
// overwrites it; otherwise a client could claim any address and dodge the
// rate limit.
app.set('trust proxy', env.TRUST_PROXY ? 1 : false);

// Security middleware
app.use(helmet({
  contentSecurityPolicy: {
    directives: {
      defaultSrc: ["'self'"],
      styleSrc: ["'self'", "'unsafe-inline'"],
    },
  },
}));

// Rate limiting
app.use(limiter);

// CORS
// CORS: only the configured origins. The client sends its token in a
// header, so credentials stay off.
app.use(cors({
  origin: env.CORS_ALLOWED_ORIGINS.includes('*') ? '*' : env.CORS_ALLOWED_ORIGINS,
  methods: ['GET', 'POST', 'PUT', 'DELETE', 'OPTIONS'],
  allowedHeaders: ['Authorization', 'Content-Type'],
  maxAge: 600,
}));

// Compression
app.use(compressionMiddleware);

// Body parsing middleware
// The API takes JSON only, and small bodies.
app.use(express.json({ limit: env.MAX_BODY_BYTES }));

// Security headers
app.use(securityHeaders);

// Logging
if (env.NODE_ENV !== 'test') {
  app.use(morgan('combined', {
    stream: { write: (message: string) => logger.info(message.trim()) },
  }));
}

// API routes
app.use(env.API_PREFIX, routes);

// 404 handler
app.use((req: Request, res: Response, next) => {
  next(new NotFoundError(`Route ${req.originalUrl} not found`));
});

// Global error handler
app.use(errorHandler);

export default app;
