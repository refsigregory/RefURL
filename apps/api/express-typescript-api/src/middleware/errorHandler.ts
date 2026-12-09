import { Request, Response, NextFunction } from 'express';
import { UniqueConstraintError } from 'sequelize';
import { AppError } from '../types/errors';
import logger from '../utils/logger';

const CODES: Record<number, string> = {
  400: 'bad_request',
  401: 'unauthorized',
  403: 'forbidden',
  404: 'not_found',
  409: 'conflict',
  413: 'payload_too_large',
  422: 'validation_error',
  429: 'too_many_requests',
  503: 'service_unavailable',
};

/** The status and client-safe message for any thrown value. */
const describe = (err: unknown): { status: number; message: string } => {
  if (err instanceof AppError) {
    return { status: err.statusCode, message: err.message };
  }
  if (err instanceof UniqueConstraintError) {
    return { status: 409, message: 'This value is already taken' };
  }
  // body-parser errors carry a 4xx `status` and a `type`.
  const parserError = err as { status?: number; type?: string };
  if (parserError?.type === 'entity.parse.failed') {
    return { status: 400, message: 'Request body must be valid JSON' };
  }
  if (parserError?.type === 'entity.too.large') {
    return { status: 413, message: 'Request body is too large' };
  }
  return { status: 500, message: 'Internal server error' };
};

/**
 * Writes every error in the shared envelope. Unexpected errors are logged
 * and answered with a generic message, so internal causes never leak.
 */
export const errorHandler = (
  err: unknown,
  req: Request,
  res: Response,
  // Express recognises an error handler by its four parameters.
  // eslint-disable-next-line @typescript-eslint/no-unused-vars
  next: NextFunction
): void => {
  const { status, message } = describe(err);

  if (status >= 500) {
    logger.error(err);
  }

  res.status(status).json({
    success: false,
    message,
    error: {
      message,
      code: CODES[status] ?? 'internal_error',
    },
  });
};

/** Forwards a rejected promise from an async handler to the error handler. */
export const asyncHandler =
  <Req extends Request>(
    fn: (req: Req, res: Response, next: NextFunction) => Promise<unknown>
  ) =>
  (req: Request, res: Response, next: NextFunction): void => {
    Promise.resolve(fn(req as Req, res, next)).catch(next);
  };
