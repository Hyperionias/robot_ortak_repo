#include "lqr_controller.h"
#include "config.h"
#include <math.h>

void LqrController::reset() {
    _uHistD[0] = _uHistD[1] = 0.0f;
    _uHistY[0] = _uHistY[1] = 0.0f;
    _xStart = _xGoal = _xRefCurr = 0.0f;
    _psiStart = _psiGoal = _psiRefCurr = 0.0f;
    _trajElapsed = 0.0f;
    _trajDuration = 0.0f;
    _trajActive = false;
    _activeDir = MotionDir::NONE;
}

void LqrController::startMove(float deltaX, float deltaPsi, float durationSec) {
    _xStart       = _xRefCurr;
    _xGoal        = _xRefCurr + deltaX;
    _psiStart     = _psiRefCurr;
    _psiGoal      = _psiRefCurr + deltaPsi;
    _trajElapsed  = 0.0f;
    _trajDuration = max(durationSec, 0.5f);
    _trajActive   = true;

    if (fabsf(deltaPsi) > fabsf(deltaX) && fabsf(deltaPsi) > 0.01f) {
        _activeDir = (deltaPsi > 0.0f) ? MotionDir::TURN_LEFT : MotionDir::TURN_RIGHT;
    } else if (fabsf(deltaX) > 0.01f) {
        _activeDir = (deltaX > 0.0f) ? MotionDir::FORWARD : MotionDir::BACKWARD;
    } else {
        _activeDir = MotionDir::NONE;
        _trajActive = false;
    }
}

void LqrController::holdPosition(float currentX, float currentPsi) {
    _xStart       = currentX;
    _xGoal        = currentX;
    _xRefCurr     = currentX;
    _psiStart     = currentPsi;
    _psiGoal      = currentPsi;
    _psiRefCurr   = currentPsi;
    _trajElapsed  = 0.0f;
    _trajDuration = 0.0f;
    _trajActive   = false;
    _activeDir    = MotionDir::NONE;
}

void LqrController::nudgeRef(float stepX, float stepPsi) {
    _trajActive = false;
    _activeDir  = MotionDir::NONE;
    _xRefCurr   += stepX;
    _psiRefCurr += stepPsi;
    _xStart      = _xGoal   = _xRefCurr;
    _psiStart    = _psiGoal = _psiRefCurr;
}

void LqrController::updateTrajectory(float dt) {
    if (!_trajActive) return;

    _trajElapsed += dt;
    if (_trajElapsed >= _trajDuration) {
        _xRefCurr   = _xGoal;
        _psiRefCurr = _psiGoal;
        _trajActive = false;
        _activeDir  = MotionDir::NONE;
        return;
    }

    float tau = _trajElapsed / _trajDuration;
    float tau3 = tau * tau * tau;
    float s = tau3 * (10.0f - 15.0f * tau + 6.0f * tau * tau);

    _xRefCurr   = _xStart   + (_xGoal   - _xStart)   * s;
    _psiRefCurr = _psiStart + (_psiGoal - _psiStart) * s;
}

void LqrController::computeControl(const StateVector& st, float& outTSum, float& outTDiff) {
    using namespace LQRGains;

    float e_d[4] = {
        st.x - _xRefCurr,
        st.theta,
        st.x_dot,
        st.theta_dot
    };

    float T_sum = -(KX_D[0]*e_d[0] + KX_D[1]*e_d[1] + KX_D[2]*e_d[2] + KX_D[3]*e_d[3])
                  - (KU_D[0]*_uHistD[0] + KU_D[1]*_uHistD[1]);

    float e_y[2] = {
        st.psi - _psiRefCurr,
        st.psi_dot
    };

    float T_diff = -(KX_Y[0]*e_y[0] + KX_Y[1]*e_y[1])
                   - (KU_Y[0]*_uHistY[0] + KU_Y[1]*_uHistY[1]);

    _uHistD[1] = _uHistD[0];
    _uHistD[0] = T_sum;

    _uHistY[1] = _uHistY[0];
    _uHistY[0] = T_diff;

    outTSum  = T_sum;
    outTDiff = T_diff;
}
